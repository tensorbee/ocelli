# F-305, Overlay surface for apps, option A

**Status**: approved
**Epic ref**: E17.12
**Sprint**: S52
**Estimate**: 3 d, provisional. The backlog row is amended to option A at 1w (OQ1, answered), earlier draft R7 2 to 3 d
**Implementer**: a Claude agent for every part, the overlay surface, the React slot, the browser rows and the LLD and README paragraphs. Every change is reviewed by a separate Claude agent who is not its author (operator, 2026-12-08, S52 design round, no GLM).

Every Ocelli `file:line` below was re-read on `sprint/s52` at `7b70c908`. Target paths are under `/data/projects/dicom-tools/frontend/src` on `feature/operator-workspace` at `a885d19a`, read only.

## Normative source, transcribed

### The operator's ruling, 2026-12-03 (`.claude/scratch/s50-designs/INDEX.md`, decision 3)

> "R7 OQ1, overlays: option A. Ocelli exposes a PixelMap and the image-to-element transforms, and the app's own editors (about 2,400 lines) keep running on top. The draft plan's S51 line "drawing and interaction move to R7's surface" is withdrawn."

### The backlog row, `docs/sprints/BACKLOG.md:485`, as amended by the operator on 2026-12-08

> "Overlay surface for apps, option A: a public pixel map of image to element transforms and its inverse, a change notice on every display change, and a layer above the canvas, so the app's own shape editors, pointer handling and hit-testing run unchanged on an Ocelli viewport | All | 1w | F-301"

The row it replaced read "Overlay and tool surface for apps: public calls that let an app draw and edit its own shapes, polygon, rectangle, curve band and free annotation, on an Ocelli viewport, with pointer dispatch, hit-testing and image to canvas transforms" at 3w, which sized option B.

### HLD section 12, `docs/hld/09-migration.md`

> "the new library enables on a plain DOM element and dispatches events on it, exactly as cornerstone does."

### Decision D3, `docs/hld/11-decision-log.md`

> "Pixels never cross the boundary"

The overlay never reads image pixels. The target's fill preview rasterises the app's own shapes, not the image.

### The view mapping, `docs/lld/viewport.md` "The mapping"

> "Image space origin is the top-left corner of texel `(0, 0)`."

> "3. Rotation is clockwise on the y-down plane. A quarter turn sends `(dx, dy)` to `(-dy, dx)`."

> "`camera_matrix` is the inverse of that map, column-major `f32`."

"Canvas, index and world": "Image x and y are the index plus one half. DICOM PS3.3 C.7.6.2.1.1 puts integer column `i` and row `j` on the pixel centre, and image space stores the corner of texel `(0, 0)`."

### The target's convention, `viewer/maskShapes.ts:7-8`

> "Image pixel coordinates as floats, x to the right, y down. Pixel (i, j) covers [j, j+1) x [i, i+1), a pixel is in a shape when its centre is."

(The source joins the last clause with a semicolon.) Both put the origin at the corner of the first pixel, so a mask moves between them with no half-pixel shift. The vendored `cornerstone-2.6.1.min.js` view transform ends `r.translate(-u/2,-d/2)` with `u, d` the image's columns and rows, the same corner origin.

### The target's map, `viewer/StackViewport.tsx:637-693`

```ts
export type PixelMap = {
  rows: number
  cols: number
  scale: number
  cx: number
  cy: number
  tx: number
  ty: number
  affine?: { a: number; b: number; c: number; d: number; e: number; f: number }
}
// canvas x = a*px + c*py + e, canvas y = b*px + d*py + f
```

`toElement` uses the affine when present, `toImage` inverts it with `det = a*d - b*c`. The affine is sampled from `pixelToCanvas` at three points (`:663-670`). The component renders `overlay?.(map)` as a sibling of the cornerstone element inside the pointer-handling wrapper (`:522-536`).

## What the specification does not cover

1. **The map's shape.** Ocelli always has the affine, so its map carries `rows`, `columns`, the six affine numbers, the derived `scale` and the presented generation. The target's fallback fields (`cx`, `cy`, `tx`, `ty`) are an adapter concern. The target already builds its own `PixelMap` for a non-DICOM `<img>` (`pages/assurance/ReportBounds.tsx:89-104`), which shows the type is the app's and stays the app's.
2. **When the map changes.** The bitmap is committed by a worker and the DOM by the main thread, so they composite independently. The map is derived from the **presented** readback (F-301 posts one with every `presented`), never from the requested display, so an overlay is never ahead of the bitmap. The residual lag during a drag is measured (AC6).
3. **The helpers' names.** `imageToElement` and `elementToImage` (INDEX routine 29), pure functions over one map snapshot, so an overlay render reads one consistent map rather than whatever readback arrived last. F-301's `imageToCanvas` and `canvasToImage` stay as the view's live reads.
4. **Element px.** The map is in canvas CSS px from the canvas's top-left. F-301's canvas fills its host, so for a host with no border or padding canvas px are element px, which is the target's stated assumption (`StackViewport.tsx:637-643`).

## Problem and reproducer

With F-301 alone a port can call `view.imageToCanvas`, but has no notification telling it when to re-render its overlay, and `OcelliStackView` has no slot to layer an overlay over the canvas. A pan drawn by the worker would leave the app's masks where they were until something else re-rendered. Reproducer once F-301 lands: pan a view through `setDisplay` with an SVG rectangle drawn at image `(0, 0)` to `(columns, rows)` from `imageToCanvas`, and the rectangle does not follow.

### What the target needs from Ocelli, read from its editors

| Editor | What it calls on the imaging library | Where |
|--------|--------------------------------------|-------|
| `pages/HeadBoxes.tsx` (1,160 lines) | `PixelMap`, `toElement`, `toImage` only. Pointer handlers are on its own layer `div` (`:680-689`), hit tests are its own `near` and `same` in element px through `toElement` (`:433-438`), shapes are SVG and positioned `div`s | `:28`, `:413-418`, `:581-760` |
| `pages/refine/RefineBoxes.tsx` (1,230 lines) | the same three, plus `PaintedMasks`, a 2D canvas of `cols` by `rows` placed with CSS `matrix(a, b, c, d, e, f)` built from `toElement` at three points | `:42`, `:143-180`, `:455`, `:619-795` |
| `pages/CoordsProbe.tsx` | the same three | `:6`, `:45`, `:77-84` |
| `pages/OcrSweep.tsx` | through `HeadBoxes` | |
| `viewer/maskShapes.ts` (499 lines), `refine/maskEdit.ts` | nothing from the library. Centripetal Catmull-Rom bands, even-odd polygons, key-slice interpolation, the twin of the backend's Python module | `:1-25` |

So the app needs three things: a map that tracks the presented bitmap, a change notification, and a layer above the canvas that does not intercept its own pointer handling. It draws, edits and hit-tests everything itself.

### How option A meets the amended row, and what the old wording asked that it does not

| Old backlog phrase | What option A provides | What it does not |
|----------------|------------------------|------------------|
| "public calls that let an app draw and edit its own shapes, polygon, rectangle, curve band and free annotation" | the map, its change event, the two helpers, the overlay slot. The app's editors draw and edit | any Ocelli shape type, editor or renderer |
| "pointer dispatch" | the guarantee that Ocelli adds no pointer, wheel, key or context-menu listener to the host or the canvas, so the app's own handlers on its wrapper receive every event and may `preventDefault` (AC8) | `createPointerDispatch` (`packages/core/src/pointer.ts:199`), which emits camera commands the target does not use |
| "hit-testing" | an exact transform, so the app's element-px hit tests are correct at every ratio (AC5) | Ocelli hit tests. `markNearGeometry` (`sculpt.ts:358`) and `nearestControlPointIndex` (`marks.ts:180`) are the folder viewer's marks, and the operator ruled that mask geometry stays the app's |
| "image to canvas transforms" | `imageToElement`, `elementToImage`, and F-301's live reads | |

The old wording read as option B, an Ocelli-native shape surface, and its 3w sized option B. The operator amended the row to option A at about 3 days, booked as 1w (OQ1, answered). Each clause of the amended row maps to this plan: the public pixel map and its inverse are `pixelMap`, `imageToElement` and `elementToImage`, the change notice is `onView` and `useStackPixelMap`, and the layer above the canvas is `OcelliStackView`'s `overlay` slot.

### What changed since R7

- R7's survey is still accurate: `createAnnotationLayer` (`annotation.ts:274`), `createPointerDispatch` (`pointer.ts:199`), `markNearGeometry` (`sculpt.ts:358`), `sculptPush` (`:1007`), `nearestControlPointIndex` (`marks.ts:180`) are at the same lines, and none fits the target's editors for the reasons in the table above.
- The operator chose option A on 2026-12-03, so option B is no longer sized here.
- The target added `ReportBounds.tsx`, which builds its own `PixelMap` for a PDF page image and draws the coordinate probe over a `StackViewport` with `tool="boxes"` (`:80-82`). That confirms the app owns the type.
- The release plan draft's line "Drawing and interaction move to R7's surface" (`.claude/scratch/S50-S52-release-plan-draft.md:95`) is withdrawn by the ruling. F-307's backlog row already says the editors stay.

## Scope, API and compatibility

```ts
// packages/core/src/stack-view.ts (F-301's file)
export interface StackAffine {
  readonly a: number; readonly b: number; readonly c: number;
  readonly d: number; readonly e: number; readonly f: number;
}
export interface StackPixelMap {
  readonly rows: number;
  readonly columns: number;
  /** Image px to canvas CSS px: x' = a x + c y + e, y' = b x + d y + f. */
  readonly affine: StackAffine;
  /** Canvas CSS px per image px along image x, hypot(a, b). */
  readonly scale: number;
  /** The presented batch sequence this map describes. */
  readonly generation: number;
}
interface StackView {
  pixelMap(): StackPixelMap | null;     // null before the first presented frame and after clear()
  onView(listener: (map: StackPixelMap | null) => void): () => void;
}
export function imageToElement(map: StackPixelMap, x: number, y: number): StackPoint;
export function elementToImage(map: StackPixelMap, x: number, y: number): StackPoint | null;
```

```ts
// packages/react
interface OcelliStackViewProps {
  readonly overlay?: (map: StackPixelMap | null) => React.ReactNode;
}
export function useStackPixelMap(view: StackView | null): StackPixelMap | null;
```

- `affine` is the closed-form inverse of the presented camera's 2D part in `f64`, the same inverse F-301's `imageToCanvas` uses: `a, b` are the image of the unit x step, `c, d` of the unit y step, `e, f` of the origin. It is not sampled at three points.
- `onView` fires when a `presented` message changes any of `rows`, `columns` or the six affine numbers, compared by value. It fires `null` once on `clear()`. A refused batch, an identical display and a republish of the same camera fire nothing. Listeners are removed by their returned function and all of them on `destroy()`.
- `elementToImage` returns null when `a d - b c` is 0 or not finite.
- `OcelliStackView` renders an outer `div` (`position: relative`) holding the view's host `div` and, after it, an overlay `div`, both `position: absolute; inset: 0`, the target's own layering. The overlay root sets `pointer-events: none` so the app opts each child in.
- `useStackPixelMap` subscribes through `onView` and returns the latest map as React state, for a port that keeps its own component around `useStackView`.

Non-goals: Ocelli drawing shapes, an Ocelli editor, Ocelli hit tests, any change to `annotation.ts`, `pointer.ts`, `tools.ts`, `sculpt.ts` or `ocelli-geom`, the adapter to the target's `PixelMap` (F-306 documents it, F-307 uses it).

Compatibility: additive to F-301.

## Consumer and provider map

| Consumer / entry point | Concrete provider | Caller context / policy | Observable output |
|------------------------|-------------------|-------------------------|-------------------|
| target `HeadBoxes`, `RefineBoxes`, `CoordsProbe`, `OcrSweep` through the port's adapter | `onView` or `useStackPixelMap`, `imageToElement` | re-render on change | SVG and `div`s in element px |
| target `PaintedMasks` | `map.affine` as CSS `matrix(a, b, c, d, e, f)` | the app's own raster of its own shapes | aligned fill preview |
| target pointer input | `elementToImage` on an element-local point from `getBoundingClientRect` | the app's wrapper handlers | image px |
| `OcelliStackView` callers | the `overlay` prop | rendered above the canvas | DOM overlay |
| F-301's `imageToCanvas` (unchanged) | the same readback | live read | canvas px |

## State transitions and invariants

| Entry point / starting state | Input or event | Resulting state and output | Refusal and preserved state |
|------------------------------|----------------|----------------------------|-----------------------------|
| presented, map M1 | pan batch applied and presented | `onView(M2)`, generation advanced | a batch not yet presented fires nothing |
| map M2 | refused batch | nothing | M2 |
| map M2 | identical display, or a republish of the same camera | nothing | M2 |
| map M2 | resize or ratio change presented | `onView` with the new affine | |
| map M2 | new frame of a different extent presented | `onView` with new rows and columns | |
| any | `clear()` | `onView(null)` once, `pixelMap()` null until the next presented frame | |
| any | `destroy()` | every listener removed, no further calls | |

## Ownership, commit and recovery

The map is derived state, identified by the presented generation. Nothing is acquired. A render worker trap and F-301's recovery present a new frame, which fires `onView` with the recovered camera.

## Numbered acceptance inventory

| ID | Trigger and expected behavior | Test / observation | Wrong implementation rejected | Evidence stage / owner |
|----|-------------------------------|--------------------|-------------------------------|------------------------|
| AC1 | F-301's AC9 geometry as a map, `docs/lld/viewport.md` "The mapping": 4 by 2 image, 200 by 100 canvas, fit gives `a 50, b 0, c 0, d 50, e 0, f 0`, scale 50. After `Zoom 2` and `Pan (10, -5)`: `a 100, d 100, e -90, f -55`. `imageToElement(map, 2, 1)` is `(110, 45)` and `elementToImage(map, 110, 45)` is `(2, 1)` exactly | `packages/core/src/stack-view.test.ts` fixture, hand-built readbacks | `e, f` read from the canvas-to-image matrix, a half pixel added | implementation, Claude |
| AC2 | A quarter turn on the same image and canvas, then fit (step 3, `(dx, dy)` to `(-dy, dx)`): transformed bounds 2 by 4, fit `min(200/2, 100/4) = 25`, map `a 0, b 25, c -25, d 0, e 125, f 0`. Image `(4, 2)` to `(75, 100)`. `elementToImage(imageToElement(p)) = p` for the four corners | same | `b` and `c` transposed, which gives `(4, 2)` to `(175, -100)`, or a map that ignores rotation | implementation |
| AC3 | Pixel centre, PS3.3 C.7.6.2.1.1: on AC1's fit map, image `(0.5, 0.5)` maps to `(25, 25)` and the mask convention's pixel `(0, 0)` cell `[0, 1) x [0, 1)` covers element `[0, 50) x [0, 50)` | same | an index-space map, which shifts every target mask by half a pixel, `(0.5, 0.5)` to `(50, 50)` | implementation |
| AC4 | `onView` fires once per presented change and never for a refused, identical or not-yet-presented batch. A `setDisplay` with zoom 2 fires nothing until the worker's `presented` for that batch arrives | `stack-view.test.ts`, controlled worker replies | a map derived from the requested display, which runs ahead of the bitmap | implementation |
| AC5 | In Chromium, an overlay SVG rectangle from `imageToElement(map, 0, 0)` to `imageToElement(map, columns, rows)` lies within one device px of the drawn image's edges at fit, after zoom 3, after a pan, at ratio 1, 1.25 and 2 | `packages/core/browser/stack.mjs --overlay`, element screenshot | canvas px confused with device px, the ratio applied twice | integrated browser |
| AC6 | Skew, measured. A scripted pan of 200 CSS px over 60 animation frames through `setDisplay`, the overlay re-rendered from `onView`, recorded with CDP `Page.startScreencast` at ratio 2. Per captured frame, the offset between a bright image border and the overlay rectangle in device px. Reported: frames with an offset over one device px, and the largest offset. Hard acceptance: 100 ms after the last change the offset is at most one device px. The lag during the drag is recorded, and its response is decided after it is measured (routine 28) | `stack.mjs --overlay-skew` | a claim of no skew without a measurement, an overlay that never settles | integrated browser for the settled half on this host, the drag figure from the equipped Mac batch, operator |
| AC7 | `OcelliStackView`'s `overlay` renders after and above the canvas host, receives null before the first presented frame, re-renders on `onView`, and receives null after `clear()` | `packages/react/src/OcelliStackView.test.tsx` | an overlay under the canvas, never refreshed, or holding a stale map after clear | implementation |
| AC8 | Pointer pass-through: Ocelli adds no `pointer*`, `mouse*`, `wheel`, `key*` or `contextmenu` listener to the host or the canvas, a `pointerdown` dispatched on the canvas reaches a wrapper listener with `defaultPrevented` false, a non-passive wheel listener on the wrapper can `preventDefault`, the overlay root has `pointer-events: none`, and a child with `pointer-events: auto` receives events | `stack-view.test.ts` with a listener census on the elements, `OcelliStackView.test.tsx`, and the wheel case in `stack.mjs` | a library listener that eats the app's window drag or wheel zoom | implementation and integrated browser |
| AC9 | Fill preview alignment: a 16 by 16 synthetic checkerboard drawn at zoom 8, and a 16 by 16 app-style 2D canvas painted with the same checkerboard, placed with CSS `matrix(a, b, c, d, e, f)` from the map and `image-rendering: pixelated`. Every cell edge of the two lies within one device px | `stack.mjs --overlay` | a half-pixel shift, a matrix in device px | integrated browser |
| AC10 | `elementToImage` returns null for a map whose determinant is 0 and for one with a non-finite entry, and `imageToElement` never returns a non-finite number for a finite map | `stack-view.test.ts` | a division by zero surfacing as `Infinity` in the app's SVG | implementation |

## Approach

Add `pixelMap`, `onView`, `imageToElement`, `elementToImage` to F-301's `stack-view.ts`, reusing F-301's camera inverse rather than a second one (AC1 to AC4, AC10). Then the React slot and `useStackPixelMap` (AC7, AC8). Then the browser rows and the skew instrument (AC5, AC6, AC8 wheel case, AC9).

Rejected: option B, an Ocelli-native shape surface (operator ruling). Extending `createAnnotationLayer`, which draws canvas-pixel polylines with no fill, no closed paths and no handles. A DOM event on the host for the map change, because the named event list in `packages/core/src/events.ts` decodes ring events and the map is main-thread derived state. Sampling the affine at three points as the target does, which loses exactness for nothing.

## Dependencies, write ownership and resources

- Declared: F-301. Source-level: F-301's camera inverse, its `presented` readback with the batch sequence, and its canvas layout.
- Writes: `packages/core/src/stack-view.ts` and test, `packages/core/src/index.ts`, `packages/react/src/OcelliStackView.tsx`, `packages/react/src/useStackPixelMap.ts` (new), `packages/react/src/index.ts` and tests, rows in `packages/core/browser/stack.mjs`, `docs/lld/public-api.md`, `docs/lld/viewport.md`, `README.md`.
- Safe order, the lead's: after F-301 is integrated. `stack-view.ts` is created by F-301, then written by this story, then by F-302 slice B, never concurrently. `OcelliStackView.tsx` and `packages/react/src/index.ts` are F-301's and then this story's. `stack.mjs` and `stack-render.worker.ts` are F-300's, then F-301's, then this story's and F-302 slice B's, one at a time. This story does not touch `session.rs`, `frame-cache.ts` or `viewport.ts`.
- Chromium from `tools/oracle`'s Playwright install. AC6's drag figure needs the idle equipped Mac.

## Verification and evidence reuse

`npx vitest run packages/core/src/stack-view.test.ts packages/react`, `npm run typecheck`, `npm run lint`, `node packages/core/browser/stack.mjs --overlay` and `--overlay-skew` on this host, `bin/ocelli.sh gate viewer-browser` without equipped mode and `gate viewer-browser-hosted`. Mutations: transpose `b` and `c` (AC2 red), add a half pixel (AC3 red), derive the map from the requested display (AC4 red), add a wheel listener with `preventDefault` on the canvas (AC8 red). AC6's drag figure is an equipped observation, never a Linux run. Evidence is invalidated by any change to the camera inverse, the presented message or the layering.

Development verification runs on Linux. In `gate corpus` the seven lossy decode-digest rows `syntax/j2k_lossy.dcm`, `j2k_lossy_empty_bot.dcm`, `htj2k_lossy.dcm`, `htj2k_lossy_empty_bot.dcm`, `jpegxl_lossy.dcm`, `jpegxl_lossy_empty_bot.dcm` and `jpegxl_xyb_rgb8.dcm` are named in this story's evidence as a known Linux environment difference and never recorded as a Linux pass. Any other corpus failure blocks.

## Boundary and tier

- wasm-bindgen: not touched
- Pixels across the boundary: no. The map is six numbers from the 96-byte readback and the facts' extent.
- Render-loop allocation: none in the worker. The main thread allocates one small map object per presented change, outside the worker's render loop.
- unsafe: none
- Tier A (WebGPU): n/a for the overlay itself, which is DOM. The map follows F-301's CPU route on every tier.
- Tier B (WebGL2): n/a, the same.
- Tier C (CPU): n/a, the same.

## Tests

| Category | What it proves | Where |
|----------|----------------|-------|
| fixture | AC1 to AC3, `docs/lld/viewport.md` and PS3.3 C.7.6.2.1.1 | `packages/core/src/stack-view.test.ts` |
| unit | AC4, AC7, AC8, AC10 | `stack-view.test.ts`, `OcelliStackView.test.tsx` |
| browser | AC5, AC8 wheel, AC9 | `packages/core/browser/stack.mjs --overlay` |
| bench | AC6 | `stack.mjs --overlay-skew` |

## Parity surface covered

None of Appendix B's tool-class rows. The target uses no cornerstone tool class, and this story adds none.

## Deviations

None.

## LLD impact

`docs/lld/public-api.md` (the stack view's pixel map, `onView`, the helpers, the React overlay slot), `docs/lld/viewport.md` (the map is the presented camera's inverse).

## User-facing documentation impact

README: an overlay example, a rectangle in image px drawn over the view. `use.html` and `more.html`: no change, the folder viewer does not use it.

## Open questions

### Answered by the operator, 2026-12-08, S52 design round ("Accept all recommendations")

- **OQ1, the backlog row described option B and sized it at 3w.** Answer: option (a). The F-305 row is amended to option A, "Overlay surface for apps, option A: a public pixel map of image to element transforms and its inverse, a change notice on every display change, and a layer above the canvas, so the app's own shape editors, pointer handling and hit-testing run unchanged on an Ocelli viewport", about 3 days, booked as 1w. What it changed: the row in `docs/sprints/BACKLOG.md`, `SPRINT_PLAN.md`, `CURRENT_SPRINT.md` and `allocation.json` was amended with this plan's approval, the title and estimate here follow it, the normative-source quotation is the amended row, and the reconciliation table now maps the amended clauses.
- **Implementers.** Every part is implemented by a Claude agent and reviewed by a separate Claude agent who is not its author, no GLM. The LLD and README paragraphs moved from GLM to Claude.

### Answered earlier, reused

- R7 OQ1, option A or B: option A (operator, 2026-12-03).
- R7 OQ2, skew response: decided after AC6 measures (INDEX routine 28).
- R7 OQ3, helper names: `imageToElement` and `elementToImage` (routine 29). The guide maps them to the target's `toElement` and `toImage`.

## Implementation notes

Recorded by the implementer on 2026-12-09, against `work/f-305-claude` at base `7e004f58`.

### Write-list additions

- `tools/bench/subjects.json`, the row `stack_view.overlay_skew`, the bench row for AC6, registered the way F-301 registered `stack_view.cine_rate` and `stack_view.worker_memory`. `python3 scripts/bench_check.py` passes.
- `packages/core/README.md`, `packages/react/README.md`, `examples/folder-viewer/src/use.html` and `examples/folder-viewer/src/more.html`, by `/implement-feature` section 7, since each documents the stack view or `OcelliStackView`.
- `packages/core/src/index.test.ts`, the published runtime surface, for the two helpers.
- `packages/react/src/useStackPixelMap.test.tsx`, beside the new hook.

### Contradictions between this plan and the tree

1. A readback rides on four replies, `presented`, resident `shown`, `displayed` and `resized`, not on `presented` alone. AC4's held reply is therefore `displayed`.
2. The batch `seq` does not advance on a resize or a new frame, so it cannot identify the map. `generation` is a count the view advances at every change it reports.
3. The 96-byte readback carries no rows or columns. They come from the facts of the reply that drew the frame, which is the drawn frame even when a newer `show` superseded it.
4. AC1's "exactly" cannot hold from an f32 camera, since f32(0.02) inverts to 50.0000011. The fixtures check the plan's values to 1e-4 and add exact cases where f32 holds the camera, 64 and 128 pixels per image pixel.
5. "An overlay is never ahead of the bitmap" is false as measured. The readback is posted when the worker has drawn, before the browser composites the worker's canvas, so the overlay can lead. F-301 also posted one display batch per animation frame whether or not the last was answered, so on this host the last `onView` came 2.2 to 3.3 s after the last `setDisplay`. That backlog is fixed in `stack-view.ts`: at most one batch is in flight and a display wanted meanwhile is held, latest wins. AC6's settled half is measured from the last `onView`.

### Choices the plan left open

- The map drops to null when a trap removes the canvas, and the recovered frame fires the recovered camera.
- `clear()` ignores every readback the worker posted before its `cleared` reply.
- `pixelMap()` and `onView` do not throw after `destroy()`, so a React store reading them during unmount sees null.
- A listener's throw is reported through `reportError`.
- AC9's "zoom 8" is read as 8 CSS pixels per image pixel at fit, since zoom 8 over fit would show 2 by 2 cells.
- `OcelliStackView`'s `className` moved from the host to the new outer `div`.

### The overlay offset: a ruling, a signed re-measure, and its reversal, S52

1. **First ruling.** After F-305 review pass 1 the operator ruled that `onView` deliver each map on the animation frame after its readback arrives, to approximate the frame the render worker's canvas reaches the screen. It was implemented with a fake `requestAnimationFrame` in the unit tests.
2. **Signed re-measure.** `stack.mjs --overlay-skew` was changed to report the offset signed, positive when the overlay is ahead of a pan to the right. The figures before it were unsigned, and the earlier notes called the offset a lead. The signed runs show the overlay mostly lags. With frame delivery, four runs under a load average of 3 to 5.5 from other work on the host left 11 to 17 of 19 to 25 captured frames more than one device pixel apart, lagging by up to 46 device pixels and leading by up to 34, with the last `onView` 93 to 141 ms after the last `setDisplay`. Two runs with immediate delivery under the same load left 17 of 31 and 23 of 35 apart, lagging by up to 34 and 26 and leading by up to 20 and 2. The deferral did not reduce the offset on this host.
3. **Reversal.** The operator saw the signed figures and reversed the ruling. `onView` delivers the newest map synchronously as its readback arrives, and the animation-frame deferral and its tests are removed. Two runs after the reversal at a load average near 0.5 left 40 of 42 and 30 of 40 captured frames apart, lagging by up to 26 device pixels and leading by at most 2, with the last `onView` 96 and 62 ms after the last `setDisplay` and the offset 0.00 device pixels 100 ms after it.

Every figure here is a Linux development number, headless Chromium at ratio 2, not a bound. The figure on the equipped Mac is still owed.

The plan states no bound on how long after the last `setDisplay` the map keeps moving, so `--overlay-skew` prints that time and does not assert it.

### Review pass 1 fixes

- D1: `publishMap` stops once a listener moves the map on, so a listener that calls `clear()` leaves every listener on null.
- D2: the held display is not posted on a trap or destroy settle, and a display set during the recovery's bind reaches the new worker as well as the replay. The LLD and the comment now say so.
- S1: `OcelliStackView`'s outer `div` carries no inline style. An inner `position: relative` box fills it, so a `className` such as `absolute inset-0` positions the view. A Chromium layout probe measured the outer, host and canvas at 400 by 320 in a 400 by 320 parent.
- S2, N1: tests pin the `unmount` flight reset (P1), the `cleared` blanking reset (P4), the unsubscribe check during a delivery and the per-call subscription wrapper.
