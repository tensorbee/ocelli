# F-301, StackViewport drawing into the caller's element, and its React binding

**Status**: approved
**Epic ref**: E17.8
**Sprint**: S52
**Estimate**: 11 to 14 d, provisional (backlog 3w, earlier draft R3 9 to 12 d). The design round added `prefetch` and the file-LUT call and moved the aspect and port-scoping work to F-300
**Implementer**: a Claude agent for every slice, A to F. Every change is reviewed by a separate Claude agent who is not its author (operator, 2026-12-08, S52 design round, no GLM).

Every Ocelli `file:line` below was re-read on `sprint/s52` at `7b70c908`. Target paths are under `/data/projects/dicom-tools/frontend/src` on `feature/operator-workspace` at `a885d19a`, read only.

## Normative source, transcribed

### HLD section 12, `docs/hld/09-migration.md`

> "the new library enables on a plain DOM element and dispatches events on it, exactly as cornerstone does. That single constraint is what makes incremental replacement possible."

> "Strangler by viewport type - stack viewports first, being the highest-volume and lowest-risk surface, then MPR, then 3D."

(The HLD uses an em-dash where this quotation shows a hyphen, because the prose checker covers this file.)

### HLD section 24, `docs/hld/21-worker-protocol.md`

```text
main -> decode : { kind:'decode', seriesId, frameIndex, buffer } [transfer]
decode -> render : { kind:'frame', frameId, buffer, meta } [transfer]
main -> render : { kind:'commands', buffer } [transfer]
render -> main : drained event ring [copy]
```

> "Three roles: the main thread, N decode workers each with its own WebAssembly instance, and one render worker owning the GPUDevice and every OffscreenCanvas. Decode workers never touch the GPU, the render worker never decodes."

(The HLD separates the last two clauses with a semicolon.)

### HLD section 17.4, `docs/hld/14-the-boundary-in-code.md`

```rust
pub struct ViewportState {
    pub camera: [f32; 16],
    pub voi_center: f32,
    pub voi_width: f32,
    pub slice_index: u32,
    pub num_slices: u32,
    pub flags: u32, // bit 0 invert, bit 1 loading, bit 2 error
    pub _pad: [u32; 3],
}
```

> "Copied into a JS-owned buffer on request. Never returned as a JS object graph."

### Decision log, `docs/hld/11-decision-log.md`

| # | Decision | Consequence |
|---|----------|-------------|
| D3 | Pixels never cross the boundary | The main architectural gain |
| D4 | Events polled from a ring, per frame | Removes the hot-path crossing, free coalescing |
| D5 | Single-threaded, one instance per worker | Stays on stable Rust |

### HLD section 26, `docs/hld/23-performance-rules.md`

> "No allocation in the render loop."

> "Batch pointer events into one command buffer per animation frame. Never cross the boundary per event."

### The view mapping, `docs/lld/viewport.md` "The mapping"

> "Image space origin is the top-left corner of texel `(0, 0)`. The centre is `(columns / 2, rows / 2)`. A point moves in this order.
> 1. Spacing scales the offset from the centre. Column millimetres scale x. Row millimetres scale y.
> 2. Flip reflects about the centre.
> 3. Rotation is clockwise on the y-down plane.
> 4. Scale is `fit_scale * zoom`.
> 5. Translation is the letterbox anchor, then the pan, then the index shift."

> "`fit` sets pan to zero and zoom to 1. It keeps rotation, flip, spacing and the index shift. The scale is the largest one that places the axis-aligned bounds of the transformed image inside the canvas. The leftover margin is split equally on that axis."

> "`camera_matrix` is the inverse of that map, column-major `f32`. The fragment shader divides the device position by the device pixel ratio first, then multiplies `(css_x, css_y, 0, 1)` by it"

`crates/ocelli-render/src/extent.rs:30-39`, the one definition of the backing store: "Each axis is `round(css * dpr)` with [`f64::round`], which is half away from zero, then a saturating conversion to `u32`."

`crates/ocelli-viewport/src/view.rs:132-195`: `set_pan` and `set_zoom` replace the values ("This does not refit and does not pan"), and `fit` is the only writer of `fit_scale` and the anchor. Nothing calls `fit` on a resize (`crates/ocelli-viewport/src/commands.rs:633` is the only caller).

### DICOM PS3.3

- C.7.6.2.1.1: "The Image Position (0020,0032) specifies the x, y, and z coordinates of the upper left hand corner of the image, it is the center of the first voxel transmitted." The centre of pixel `(0, 0)` is image space `(0.5, 0.5)` (`docs/lld/viewport.md` "Canvas, index and world").
- 10.7.1.3, Pixel Spacing (0028,0030): "the physical distance in the patient between the center of each pixel, specified by a numeric pair - adjacent row spacing (delimiter) adjacent column spacing in mm." The first value is the vertical spacing.
- C.11.6.1, Presentation LUT Shape INVERSE: the output is inverted so the minimum input maps to the maximum output.

### Deviation D-29, `docs/hld/DEVIATIONS.md`

> "A colour frame is windowed and inverted per channel after stage 4 by `ColourWindow` in `ocelli-pixel`, which applies the existing `VoiTransform` with `VoiFunction::Linear` over `0 ..= 255` and, when inverted, the existing `PresentationTransform` INVERSE over the same range to each of R, G and B."

### The incumbent, read from the target and its vendored MIT bundle

- `viewer/StackViewport.tsx:47-54`: `Display = { windowWidth?, windowCenter?, scale?, x, y, invert }`. `scale` is CSS px per image px and `x, y` are image px (`:421-422`, `const k = s.scale ?? 1` then `x: s.x + dx / k`).
- `:612-616`: colour is drawn with the fixed VOI `{ windowWidth: 255, windowCenter: 127.5 }`, so under the incumbent's `255*((x-c)/w+.5)` the window is the identity.
- `:622-635`: `invert: d.invert` is applied to colour too. The vendored `cornerstone-2.6.1.min.js` colour LUT writes `u[m+-l]=255-d(m)` when inverted, so an inverted colour image displays `255 - v` per channel.
- `:190-204`: a `ResizeObserver` on the host calls `cornerstone.resize(node, false)`, which keeps the absolute scale and re-centres.
- `viewer/cine.tsx:11-18`: "a step is due every 1000/fps ms, but the next slice is asked for only once the current one has been shown". `CINE_RATES` tops out at 30.
- `session/clear.ts:29-39`, `blankCanvases`: every canvas in the document gets `getContext('2d')` inside a `try` and then `c.width = 0` and `c.height = 0` outside it.

## What the specification does not cover

1. **A main-thread object that owns a canvas and its render worker.** The HLD names the roles, not a shell class. The shape follows the incumbent's verbs (enable, display, resize, disable) so the migration guide maps them one to one.
2. **The name.** `StackViewport` is still the documented non-drawing state interface at `packages/core/src/viewport.ts:152`. This story ships `StackView` and `createStackView` (INDEX routine choice 17). None of the three viewer stories edits `viewport.ts`.
3. **One render worker per view, not one per page.** HLD 24 gives one render worker owning every OffscreenCanvas. The render module holds one session and one bound canvas (`bindCpuCanvas`, `crates/ocelli-wasm/src/canvas.rs:2610-2628`), so two views are two render workers. This is a departure from sections 9 and 24, recorded as D-36 (OQ1, answered). The decode pool is one per page and shared by the views, F-300's `openStackDecodePool`.
4. **Who owns the window.** The caller's `StackDisplay.window` wins when set. When it is null, each frame's own facts window applies at that frame's commit. The view never writes a window back into the caller's state. `defaultWindow()` reads the shown frame's own pair so the app can fill its display, which is what the target's `filled` does today (`StackViewport.tsx:597-604`).
5. **A caller window with no function** takes the shown frame's own VOI function from its facts, else LINEAR (operator decision 1 of 2026-12-03).
6. **Refit on a fit-basis change.** `View` refits only on `Fit`. A box resize, a device pixel ratio change, or a frame of a different extent or aspect would leave the anchor at the old centre. The render worker therefore applies `Fit`, then the current zoom and pan, in the same batch before it publishes. Zoom is kept relative to fit across a resize, so a resized panel refits and the image follows the box (OQ2, answered). The incumbent keeps the absolute scale instead, and a port that wants that recomputes zoom from `fitScale()` on `viewport.resized`.
7. **Device pixel ratio changes with the box unchanged.** A `ResizeObserver` does not fire when a window moves to a screen of another ratio. The view also listens to `matchMedia("(resolution: <dpr>dppx)")` and re-arms it on every change.
8. **Colour invert.** The RGB publisher `publishCpuColor(1)` draws stored RGB with no window and no invert (`crates/ocelli-render/src/cpu.rs:462-479`, `interleaved_native_rgb`). Colour stays shown as stored (operator decision 4), and invert is honoured per D-29's existing per-channel INVERSE with no window, because the incumbent inverts colour. This adds no formula.
9. **Blanking a transferred canvas.** No export exists. This story adds `clearCpuCanvas`.
10. **A placeholder canvas and the target's session clear.** After `transferControlToOffscreen()` Chromium refuses a `width` assignment on the element, and the target's `blankCanvases` assigns it outside its `try`. `destroy()` removes the canvas synchronously, so the target's existing `onClear` order (resets first, `clear.ts:66-75`) never reaches an Ocelli canvas. The guide (F-306) and the port (F-307) carry the rest.
11. **Non-square pixels.** Ocelli's fit keeps the whole transformed image inside the box. The incumbent scales one axis by the spacing ratio after choosing its fit, so a non-square image can overflow. This plan follows `View::fit` and the guide states the difference.
12. **Prefetch without display.** The target loads the next four files ahead while cine plays (`viewer/StackViewport.tsx:361-368`, `PREFETCH = 4` at `:61`). `prefetch(indices)` fetches, decodes and accepts frames into the render worker's cache without committing them to the display, under the operator's answer to F-306's open question.
13. **A window on a frame whose stage 2 is the file's VOI LUT.** F-300 keeps `Presentation::set_window`'s refusal. The view surfaces it as a named `voi-lut-active` error event and offers `useFileVoiLut(false)`, which drops the file's LUT through F-300's `accept_voi_lut(enable 0)` so the caller's window applies.

## Problem and reproducer

A page that installs `@ocelli/core` and `@ocelli/react` cannot draw a stack into its own element. No published call creates a canvas, transfers it, starts a render worker, shows image N and tears it down. `@ocelli/react`'s `OcelliViewport` renders a bare `div` (`packages/react/src/OcelliViewport.tsx:62-70`) and `useOcelliViewport` returns `drawing: TIER_C_DRAWING` (`packages/react/src/useOcelliViewport.ts:103`), the constant `"unavailable"` (`packages/core/src/viewport.ts:54`). Reproducer: `grep -n 'canvas' packages/react/src/*.tsx packages/core/src/index.ts` finds no drawing surface.

The target's needs 7, 8, 10, 12 to 18, 20 to 22 (inventory "Flat list") are this story. The target's nine `<StackViewport` call sites (`StudyPage.tsx:675,695,706`, `ReleaseViewerPage.tsx:132`, `AssuranceRefinement.tsx:1083,1397`, `assurance/EntryPane.tsx:115`, `assurance/ReportBounds.tsx:80`, `refine/RefineStudyPage.tsx:315`) all go through one app component, `viewer/StackViewport.tsx`, so the API is derived from what that one component calls.

### What changed since R3

- Nothing R3 depends on has landed. S50 and S51 delivered other stories. `stack-view.ts`, the packaged workers and `FrameFacts` do not exist.
- The CPU canvas exports moved to `crates/ocelli-wasm/src/canvas.rs:2610-2760` (R3 cited `:1178-1319`). `release_series` is at `session.rs:825` and its export at `:2151`. `draw_committed_rgb` is still `:1436`.
- The target grew from six viewer sites to nine (`ReleaseViewerPage`, `EntryPane`, `ReportBounds` are new since 2026-12-02). Each uses the same component, so no new call shape.
- New findings: the colour invert gap (decision 8), the refit-on-resize gap (decision 6, OQ2), the ratio-change gap (decision 7), the aspect record the packaged render worker must carry (assumption A4, now F-300's scope), the `blankCanvases` hazard (decision 10), and the section 9 and 24 departure (OQ1, D-36).
- R3 OQ7 is answered (operator decision 4). R3 OQ1 to OQ6 are answered by INDEX routine choices 17 to 22.

## Scope, API and compatibility

In scope: `packages/core/src/stack-view.ts` (main thread), the render worker's additions for this story, `clearCpuCanvas`, colour invert on the RGB stack route, `prefetch(indices)`, the `voi-lut-active` refusal and `useFileVoiLut`, the `@ocelli/react` hook and component, the browser harness rows, the two measurements.

Non-goals: GPU drawing on tiers A and B (operator option A), rotation and flip controls (the target sets neither, though the transforms carry them), MPR, volume, any built-in pointer gesture (the target's are its own handlers), a synchronizer object, the overlay map and its change event (F-305), single-frame release (F-302).

### The F-300 interface this story uses

Each row was an assumption in the draft and is now settled by F-300's approved plan (`.claude/plans/F-300-design.md`). A2, A4 and A5 are in F-300's scope alone, and this story cites them and writes none of them.

| # | Interface | Used here for | F-300 approved plan |
|---|---------|---------------|-------------|
| A1 | `packages/core/src/stack-render.worker.ts` and `stack-decode.worker.ts` ship in `dist`, with an internal protocol documented in `docs/lld/public-api.md` that F-301 may change | This story extends the render worker protocol | agrees ("so F-301 may change it") |
| A2 | A decode pool that several views share, and one render worker per view, D-36 | `StackViewOptions.pool` | F-300 scope item 10: `openStackDecodePool` returns a shared `StackDecodePool`, and the view calls `startStackRenderWorker(pool)` and `connectStackRenderWorker(pool, worker)`. F-300 AC21 |
| A3 | `FrameFacts` and `readFrameFacts` in `frame-facts.ts`, `kind`, `columns`, `rows`, `window: FrameWindow \| null`, `windowSource` | rows, columns, the default window, the RGB route choice | agrees, a colour frame reads `window: null` |
| A4 | The decode worker forwards the display aspect record (`readDisplayAspectRecord`, `packages/core/src/bulk.ts:709-718`) and the render worker commits through `apply_frame_commands_with_aspect`, as the folder viewer does (`examples/folder-viewer/src/render-worker.js:696-710`) | AC10, non-square pixels | F-300 scope item 11, F-300 AC22 |
| A5 | One `MessagePort` per decode worker per render worker, frames routed by port, and a decode worker that records the ports its staged body serves, so a `release` is scoped to one view and one view never aborts another's fetch | Two views on one pool, `clear()` | F-300 scope item 12, F-300 AC23 |
| A6 | F-299's `fetch` handler in the decode worker and its refusal vocabulary | `show` of an uncached index | agrees, F-300 slice F |
| A7 | The render worker publishes after each accepted commit or batch | `presented` | agrees |
| A8 | While a VOI LUT Sequence is installed, `SetWindow` is refused whole, and `accept_voi_lut(enable 0)` removes the LUT | A caller window on such a frame raises a named `voi-lut-active` error event and the LUT stays. `useFileVoiLut(false)` drops it | F-300's Open question 4, answered (a) by the operator on 2026-12-08 |

### Public TypeScript, `@ocelli/core`

```ts
// packages/core/src/stack-view.ts
export type StackEntry = FrameSource;   // F-299: { url, frame }, url resolved against document.baseURI, frame 0-based
export interface StackWindow {
  readonly center: number;       // finite
  readonly width: number;        // finite, > 0
  readonly fn?: VoiFunction;     // absent: the shown frame's own function, else "linear"
}
export interface StackDisplay {
  readonly window: StackWindow | null;   // null: each frame's own default, applied at its commit
  readonly invert: boolean;
  readonly zoom: number;                 // relative to fit, finite and > 0, the Zoom command
  readonly pan: { readonly x: number; readonly y: number }; // CSS px, the Pan command
}
export interface StackViewOptions {
  readonly pool: StackDecodePool;        // F-300's openStackDecodePool, caller-owned, shared by views, D-36. Its modules.render is this view's render module
  readonly frameBudgetBytes?: number;    // u32, default 134217728, the folder viewer's value
  readonly renderWorker?: () => Worker;  // test and CSP hook
}
export type ShowResult =
  | { readonly status: "shown"; readonly index: number; readonly facts: FrameFacts; readonly resident: boolean }
  | { readonly status: "superseded"; readonly index: number }
  | { readonly status: "refused"; readonly index: number; readonly code: string };
export interface StackPoint { readonly x: number; readonly y: number }
export interface StackView {
  readonly host: HTMLElement;
  readonly drawing: TierAvailability;    // "available" on the CPU route, else "unavailable"
  readonly route: "cpu";
  readonly length: number;
  readonly index: number;                // -1 before the first shown frame
  readonly facts: FrameFacts | null;     // the frame on screen
  readonly rows: number | null;
  readonly columns: number | null;
  setStack(entries: readonly StackEntry[]): void;
  show(index: number): Promise<ShowResult>;
  prefetch(indices: readonly number[]): void;  // cache without display, lowest priority
  setDisplay(display: StackDisplay): void;
  useFileVoiLut(enabled: boolean): void;       // default true. false drops the file's VOI LUT so the caller's window applies
  defaultWindow(): StackWindow | null;   // the shown frame's own pair, null for colour or none
  fit(): void;
  resize(): void;
  fitScale(): number | null;             // CSS px per image column at zoom 1, from the presented camera
  imageToCanvas(x: number, y: number): StackPoint | null;
  canvasToImage(x: number, y: number): StackPoint | null;
  clear(): Promise<void>;
  destroy(): void;
}
export function createStackView(host: HTMLElement, options: StackViewOptions): StackView;
```

Behaviour:

- `createStackView` calls `enableElement(host)` (`packages/core/src/seam.ts:45`) and throws `OcelliError` `InvalidOptions` when it returns null (already enabled). It appends one `<canvas>` styled `display:block;width:100%;height:100%`, calls `transferControlToOffscreen()`, starts the render worker, binds one port per decode worker of the pool, and observes the canvas with a `ResizeObserver` and the ratio with `matchMedia`. Without `OffscreenCanvas` or module workers it appends nothing, starts nothing, reads `drawing: "unavailable"`, and every `show` resolves `refused` with `no-offscreen-canvas`.
- `show(index)` routes a kept index of the current epoch to the render worker's `showResident` (`packages/core/src/frame-cache.ts:127`), and an uncached one to a decode worker: the worker this view last sent the same URL to, so F-299's staged body is reused for every frame of one file, else the next worker by round robin. A newer `show` resolves the older `superseded`, and the session's epoch and index rule refuses its late frame (`docs/lld/public-api.md` "Minimal resident stack initialization"). `shown` resolves on the `presented` message for that index and epoch, after the blit.
- `prefetch(indices)` throws `InvalidValue` for any index that is not an integer in `0..length`, and `InvalidOptions` after `destroy`, before posting anything. It skips indices already kept in the current epoch or already requested, and queues the rest below every `show`, dispatching them by the same routing only to decode workers with no request in flight from this view. Each prefetched frame carries the current epoch and is accepted into the render worker's frame cache without a commit to the display, so nothing publishes and no `frame.presented` fires. A `show` from this view sent to a worker holding this view's prefetch aborts that prefetch, under F-300's same-port rule, which is harmless. `setStack` and `clear()` drop the queue, and a late prefetched frame of the old epoch is refused by the epoch rule. The cache's budget bounds what is kept, and the LRU evicts older kept frames, never the displayed one, which is outside the cache.
- `useFileVoiLut(enabled)` is per-view state carried in the next display batch. While it is true (the default), a frame whose facts read `voi-lut` installs its LUT at commit, and a caller window on that frame is refused whole: the view dispatches an `error` event named `voi-lut-active` on the host and the drawn bytes and readback stay. While false, the render worker sends `accept_voi_lut(enable 0)` before publishing and the frame is windowed like any other. `setStack` keeps the setting.
- `setDisplay` copies the values, compares them by value with the last sent display, and posts at most one packed batch per animation frame carrying the last value (`packCommands`, `packages/core/src/commands.ts:77`). The batch carries `SetWindow` (or the window-owner flag "frame default"), `SetInvert`, `Zoom`, `Pan`. It never retains the caller's object.
- The render worker owns the window-owner flag. At a frame's commit it applies the facts window when the flag is "frame default" and never otherwise. A colour frame applies no window.
- The render worker applies `Fit`, then the current zoom and pan, when the canvas extent, the ratio, the frame's columns or rows, or its aspect changed since the last fit (decision 6).
- Every `presented` message carries the batch sequence it reflects, the index and epoch, the device extent, and the 96-byte readback copied by `copy_state` (`crates/ocelli-wasm/src/session.rs:2004`). `imageToCanvas`, `canvasToImage` and `fitScale` read only the last presented readback, in `f64`, never page-held pan or zoom. `fitScale` divides the presented image-to-canvas column length by the zoom of the batch that readback reflects.
- `imageToCanvas` inverts the column-major camera as a 2D affine: canvas `(x, y)` maps to image `(m0 x + m4 y + m12, m1 x + m5 y + m13)`. The inverse is the closed-form 2 by 2 inverse plus translation. A determinant that is not finite or whose magnitude is 0 returns null. This is the shell's only geometry arithmetic and it has a fixture (AC9).
- The render worker drains the ring once per animation frame and posts one batch, and the view dispatches each named event on the host with `dispatchOnElement` (`seam.ts:92`), `frame.presented` and `viewport.resized` among them (D4, HLD 12).
- `clear()` posts `clear`. The render worker calls `clearCpuCanvas`, then `releaseSeries` for every series it holds (`frame-cache.ts:149`), and the view posts `release` to each decode worker tagged with this view's port, so, by F-300's port scoping, a worker drops its staged body only when no other view's port is recorded for it and another view's fetch in the shared pool is untouched. It installs an empty epoch, so a late frame is refused, and resolves after every worker confirms.
- `destroy()` removes the canvas synchronously, then terminates the render worker and calls the seam's `disable` (`viewport.unmounted`). The pool stays the caller's. A second call does nothing. Every later method throws `InvalidOptions` and every later `show` resolves `refused` `destroyed`.
- A render worker trap: the view removes the old canvas, appends and transfers a new one, starts a new worker, replays the last display and the stack, and reshows the index, once per `show`. A second trap in the same `show` resolves `refused` `trap`.

### Rust

```rust
// crates/ocelli-wasm/src/canvas.rs, beside publishCpuCanvas (:2666)
/// Clear the bound canvas to transparent black and drop the retained image
/// and the committed frame, so a resize or a settle republishes nothing.
#[wasm_bindgen(js_name = clearCpuCanvas)]
pub fn clear_cpu_canvas() -> Result<(), String>;
```

It calls `clearRect` once on the bound context and never assigns `width` or `height`. The session drops its committed samples and retained image through one new `Session` method in `session.rs`.

Colour invert: `Session::draw_cpu_rgb` (`session.rs:1295`) applies D-29's `ColourWindow` with the identity window and the session's invert, through the same entry `draw_cpu_converted` uses (`session.rs:1367-1386`). Invert off keeps today's bytes exactly, because D-29's identity bypass skips the window.

### `@ocelli/react`

```ts
export function useStackView(
  host: React.RefObject<HTMLElement | null>,
  options: StackViewOptions,
): StackView | null;

export interface OcelliStackViewProps {
  readonly pool: StackDecodePool;
  readonly entries: readonly StackEntry[];
  readonly index: number;
  readonly display: StackDisplay;
  readonly className?: string;
  readonly frameBudgetBytes?: number;
  readonly onShown?: (result: ShowResult) => void;
  readonly viewRef?: (view: StackView | null) => void;
}
export function OcelliStackView(props: OcelliStackViewProps): JSX.Element;
```

The hook is what the port needs, because the target keeps its own `viewer/StackViewport.tsx` with its toolbar and pointer handlers. It creates one view per mount and destroys it on unmount. The component calls `setStack` when `entries` changes by value, `show` when `index` changes, and `setDisplay` when `display` changes by value. Prefetch and `useFileVoiLut` are reached through `viewRef`. F-305 adds the `overlay` prop.

Compatibility: additive. `OcelliViewport`, `useOcelliViewport`, `createViewportPump`, `TIER_C_DRAWING` and the `StackViewport` interface are unchanged (routine 18). `StackDisplay`, `StackViewOptions`, `StackEntry` and `StackWindow` join `OPTION_KEY_LISTS` in `options.ts`, so an unknown key is `UnknownOption`.

## Consumer and provider map

| Consumer / entry point | Concrete provider | Caller context / policy | Observable output |
|------------------------|-------------------|-------------------------|-------------------|
| target `viewer/StackViewport.tsx` through the port | `useStackView` | app holds index and display, lifted to the page for the pairs | drawn frame, `frame.presented` on the host |
| `StackView.show` | F-300 workers, F-299 `fetch`, `showResident` | URL affinity then round robin over the shared pool, epoch per `setStack` | `ShowResult` |
| `StackView.prefetch` | the same routing, a cache-only accept in the render worker | lowest priority, current epoch, cache budget | kept frames, no publish |
| `StackView.useFileVoiLut` | F-300's `accept_voi_lut(enable 0)` | per view, in the display batch | the file LUT drawn or dropped, `voi-lut-active` while it stays |
| `StackView.setDisplay` | `packCommands`, the render worker's batch | one batch per animation frame, value compare | readback on the next `presented` |
| frame default window | the render worker at commit, facts window | only when the window owner is "frame default" | drawn frame |
| `imageToCanvas`, `canvasToImage`, `fitScale` | the last presented readback | f64 inverse | canvas CSS px |
| `clear` | `clearCpuCanvas`, `releaseSeries`, `release_body` | new empty epoch | transparent canvas |
| F-302 `releaseFrame`, F-305 `pixelMap` | this view | after this story | |
| folder viewer workers (unchanged) | the same canvas exports | does not call `clearCpuCanvas` | unchanged bytes |

Units: zoom is relative to fit, pan is CSS px, both as the commands define them. The guide converts the incumbent's absolute `scale` and image-px translation with `fitScale()` (routine 19).

## State transitions and invariants

| Entry point / starting state | Input or event | Resulting state and output | Refusal and preserved state |
|------------------------------|----------------|----------------------------|-----------------------------|
| index 3 shown | `show(4)`, not kept | fetch, commit, publish, `shown` | a refusal keeps frame 3 drawn |
| `show(4)` in flight | `show(5)` | 4 resolves `superseded`, 5 draws | 4's late frame refused by index |
| frames kept | `setStack(new)` | new epoch, kept facts dropped | late frames of the old epoch refused |
| window owner caller | commit of a frame with a file pair | caller window kept | facts window ignored |
| window owner frame default | commit | that frame's own window, function from facts | the caller's display object untouched |
| colour frame shown | `setDisplay` with a window | stored RGB, invert honoured | no window applied, `defaultWindow()` null |
| frame 3 shown | `prefetch([4, 5, 6, 7])` | four frames kept, no publish, frame 3 stays drawn | a refused or aborted prefetch changes nothing visible |
| prefetch in flight | `clear()` or `setStack` | queue dropped, late frames refused by epoch | nothing kept under the new epoch |
| file VOI LUT drawn, `useFileVoiLut(true)` | `setDisplay` with a window | `voi-lut-active` error event | LUT bytes and readback unchanged |
| file VOI LUT drawn | `useFileVoiLut(false)` | LUT removed, caller window or frame default applied, one publish | none |
| any | box, ratio, extent or aspect change | `Fit`, then zoom and pan, one publish | zoom and pan values unchanged |
| drawing | `clear()` | transparent canvas, empty epoch | a resize publishes nothing, a later `show` draws |
| drawing | `destroy()` | canvas gone at return, worker gone, seam off | later calls refuse `destroyed` |
| render worker trap | next `show` | new canvas and worker, display and index replayed | a second trap refuses `trap` |

Invariants spanning consumers: a view never reads or writes another view's state, and holds no module-level state. The window owner, zoom and pan of one view change only through that view's own `setDisplay`, `fit` or `clear`.

## Ownership, commit and recovery

| Resource or visible state | Acquired or staged by | Lifetime identity | Observable commit point | Failure and duplicate-operation behavior |
|---------------------------|-----------------------|-------------------|-------------------------|------------------------------------------|
| the canvas | `createStackView` | the view, replaced on a trap | `bindCpuCanvas` returns | a refused bind removes it, `drawing` reads `"unavailable"` |
| the render worker | `createStackView` | the view | first `presented` | a trap respawns it once per `show` |
| a display batch | `setDisplay` | batch sequence number | the native applied count equals the batch, then `presented` | a refused batch keeps the last display and dispatches an `error` event, an identical display sends nothing |
| the bitmap | the CPU publishers | readback generation | `presented` | a failed publish keeps the last bitmap |
| the cleared state | `clear` | epoch | every worker confirmed | a `clear` during a `clear` resolves both after the one pass |
| a prefetched frame | `prefetch` | epoch plus index | accepted into the cache | refused by epoch after `setStack` or `clear`, evicted by the LRU under the budget, a repeated `prefetch` of a kept index posts nothing |

A `show(index)` of the index already shown resolves `shown` with `resident: true` and does not republish. A refused `setDisplay` (a non-finite zoom) throws `InvalidValue` before anything is posted, and the last display stays.

## Numbered acceptance inventory

The two sprint risks are rows AC9 to AC12 (device pixel ratio) and AC14 to AC17 (shared display).

| ID | Trigger and expected behavior | Test / observation | Wrong implementation rejected | Evidence stage / owner |
|----|-------------------------------|--------------------|-------------------------------|------------------------|
| AC1 | `createStackView` appends exactly one canvas, a second call on the same host throws `InvalidOptions`, `destroy` removes the canvas before it returns and dispatches `viewport.unmounted` once, a second `destroy` does nothing | `packages/core/src/stack-view.test.ts`, stub `OffscreenCanvas` and worker | two canvases, a destroy that leaves the seam on or removes the canvas later | implementation, Claude |
| AC2 | No `OffscreenCanvas`: `drawing` reads `"unavailable"`, nothing is appended or started, `show` resolves `refused` `no-offscreen-canvas` | same | a main-thread fallback drawing something different, D-07 | implementation |
| AC3 | `show(i)` of a kept index in the current epoch posts no fetch and resolves `resident: true`. After `setStack` the same index fetches | same, counting fetch messages | a cache keyed by index across epochs | implementation |
| AC4 | Two `show` calls in flight: the first resolves `superseded` and never publishes | same, controlled worker replies | the late frame drawn over the newer one | implementation |
| AC5 | Three `setDisplay` calls in one animation frame post one batch with the last value. An equal display posts nothing | same | a batch per call, a dropped final value | implementation |
| AC6 | Colour: an RGB frame draws its stored bytes whatever `display.window` is, including an RGB file carrying its own pair and an RGB frame right after a windowed monochrome frame. With `invert: true` stored `(10, 128, 250)` draws `(245, 127, 5)` (C.11.6.1, D-29). `defaultWindow()` is null | `session.rs` fixture for the bytes, `packages/core/browser/stack.mjs` for the drawn pixels | the caller's window applied to colour, a monochrome window leaking onto colour, invert ignored on colour | implementation and integrated browser |
| AC7 | Monochrome invert: MONOCHROME2 draws `255 - v`, MONOCHROME1 draws its stored presentation inverted again, no XOR (`public-api.md` "Commands") | `stack.mjs` | XOR with photometric | integrated browser |
| AC8 | `fit()` after pan and zoom gives the fresh-view camera bit for bit, rotation and window kept | `stack.mjs` | fit resetting the window | integrated browser |
| AC9 | Transform fixture, `docs/lld/viewport.md` "The mapping" and PS3.3 C.7.6.2.1.1: a 4 by 2 image, spacing 1 by 1, on a 200 by 100 CSS canvas, fit. Fit scale `min(200/4, 100/2) = 50`, image `(0, 0)` to `(0, 0)`, `(4, 2)` to `(200, 100)`, `(2, 1)` to `(100, 50)`, pixel centre `(0.5, 0.5)` to `(25, 25)`. After `Zoom 2`, `(0, 0)` to `(-100, -50)`. After `Pan (10, -5)` on top, `(0, 0)` to `(-90, -55)`. `canvasToImage` of each returns the image point exactly. The camera is built by hand in the test as the column-major inverse of that map. The same results at ratio 1, 1.25, 2 and 3, because the camera is in CSS px | `stack-view.test.ts` fixture rows, and the same points read off real readbacks in `stack.mjs` at each ratio | row-major reading, the inverse skipped, a half texel added, device px returned at ratio 2 | implementation and integrated browser |
| AC10 | Non-square pixels, Pixel Spacing `2\1` (PS3.3 10.7.1.3, rows 2 mm apart), 4 by 2 image, 200 by 100 CSS, fit: scale 25, `(0, 0)` to `(50, 0)`, `(4, 2)` to `(150, 100)`, `(0.5, 0.5)` to `(62.5, 25)`, through a real decode of a synthetic file | `stack.mjs` with F-300's aspect forwarding (A4, F-300 AC22) | spacing swapped, which gives `(0, 0)` to `(0, 25)`, or spacing ignored | integrated browser |
| AC11 | Ratio matrix: a 4 by 2 image fitted in a 200 by 200 CSS box at ratio 1, 1.25, 1.5, 2, and a 201 by 101 box at 1.25. The canvas bitmap is `round(css * dpr)` per axis (`extent.rs`), and the drawn image's top and bottom edges in an element screenshot in device px lie within one device px of `imageToCanvas(0, 0).y * dpr` and `imageToCanvas(4, 2).y * dpr` (50 and 150 CSS) | `stack.mjs --dpr`, Playwright `deviceScaleFactor` per run | ratio applied twice (at ratio 2 the top edge at 200 device px instead of 100 and the bottom past the bitmap), a bitmap sized in CSS px, a transform in device px | integrated browser |
| AC12 | Ratio change with the box unchanged: ratio 1 to 2 through CDP `Emulation.setDeviceMetricsOverride`. The view republishes once at the doubled bitmap, `viewport.resized` fires once, the camera bytes are unchanged | `stack.mjs --dpr-change` | a view that watches only `ResizeObserver`, so the bitmap stays at ratio 1 and blurs | integrated browser |
| AC13 | Resize: the box grows from 200 by 100 to 400 by 100 with zoom 2 and pan `(10, -5)`. The image stays centred: `imageToCanvas(2, 1)` is `(210, 45)`, zoom and pan unchanged, one publish. An unchanged box sends nothing | `stack-view.test.ts` and `stack.mjs` | the anchor left at the old centre, `(110, 45)`, or a resize that blanks without republishing | implementation and integrated browser |
| AC14 | Two views A and B share one display object D. `A.setDisplay({...D, window: W2})`: A's readback window is W2, B receives no message and its readback is unchanged bit for bit | `stack-view.test.ts` (message counts) and `stack.mjs` | a module-level display, a shared render worker, a broadcast | implementation and integrated browser |
| AC15 | D is mutated in place and passed again to B: B applies the new values. D is deep-frozen in the test, so any view write into it throws | `stack-view.test.ts` | coalescing by object identity, which skips the mutated value, and a view that writes its applied state back | implementation |
| AC16 | Window ownership: with D's window null, A shows a frame with file pair F_A and B one with F_B, each draws its own, and D is unchanged. With D's window set, A shows a new frame with a different file pair and keeps the caller's window | `stack.mjs` with two synthetic series | the facts window applied at every commit, which silently overrides the caller | integrated browser |
| AC17 | `fit()`, `resize()`, `clear()` and a trap recovery on A post nothing to B and change nothing in B's readback. `A.clear()` while B's fetch is in flight in the same decode worker still lets B's frame draw. Destroying A leaves B drawing | `stack-view.test.ts`, `stack.mjs` | crossed ports, a page-wide refit, a clear that releases every staged body in a shared pool | implementation and integrated browser |
| AC18 | Rows and columns come from the shown frame's facts, null before the first `shown` | unit | swapped axes | implementation |
| AC19 | `clearCpuCanvas`: after `clear()` every canvas pixel reads `(0, 0, 0, 0)` in an element screenshot, a following `resize()` publishes nothing, a following `show` draws. A frame whose fetch began before `clear` does not draw | `crates/ocelli-wasm` canvas host test for the state, `stack.mjs` with a delayed route for the pixels | blanking by resize, a resize that resurrects the cleared frame, a late load drawn after a session clear | implementation and integrated browser |
| AC20 | The target's `blankCanvases` loop, copied into the harness page, runs after `destroy()` with no throw and finds no Ocelli canvas. Run against a live view it throws on `width`, and the message is recorded for F-306 | `stack.mjs --session-clear` | a destroy that removes the canvas asynchronously, so the target's clear aborts before `blankDocuments` | integrated browser, observation feeds F-306 |
| AC21 | Events: one `frame.presented` on the host per presented frame, the ring drained once per animation frame in one posted batch | `stack-view.test.ts` | an event per ring entry posted separately, D4 | implementation |
| AC22 | Trap: a render worker trap during `show(5)` replaces the canvas, replays display and stack, and draws 5. A second trap resolves `refused` `trap` | `stack-view.test.ts` | a recovery that reuses the transferred canvas | implementation |
| AC23 | `useStackView` creates one view per mount and destroys it on unmount. `OcelliStackView` calls `setStack` only when `entries` changes by value, `show` when `index` changes, `setDisplay` when `display` changes by value | `packages/react/src/OcelliStackView.test.tsx` | a view recreated on every render, losing its cache | implementation |
| AC24 | Cine, measured, in two runs: resident (every frame kept) and cold with prefetch (empty cache, `prefetch` of the next 4 indices after each `show`, the target's `PREFETCH = 4`). See "Verification" for the workload, clock and threshold. At least 29.5 presented per second per view, p95 show-to-presented at most 33.4 ms, in each run | `stack.mjs --cine`, bench subject `stack_view.cine_rate` | a debug build, one view only, an unpaced loop, a cold run reported as resident | external, equipped Mac batch, operator |
| AC25 | Memory, measured: per view, the cache's `used` from `cache.pressure` never exceeds `frameBudgetBytes`, and the render worker's `memory.buffer.byteLength` grows by at most one frame's bytes over the second 100 shows | `stack.mjs --memory`, bench subject `stack_view.worker_memory` | an unbounded cache, a leak per show | external, equipped Mac batch, operator |
| AC26 | The render module stays inside `ci/wasm-size-budget.json`, measured, and the export tuple `VOLUME_EXPORTS` in `scripts/pin_and_size_check.py`, which holds `:966`, grows by exactly `clearCpuCanvas`, `cache_frame` and `set_colour_invert`, amended after review pass 1. If the module grows past its budget the implementer stops and reports to the lead, and no budget file is re-baselined | `bin/ocelli.sh wasm`, `pins` gate | an unmeasured size claim, a budget raised to fit | integration |
| AC27 | The tarball proof draws through this view from installed tarballs | F-304 | | external to this story |
| AC28 | Prefetch fills the cache without display: with index 3 shown, `prefetch([4, 5, 6, 7])` posts four fetch requests, publishes nothing, dispatches no `frame.presented`, and leaves the readback bytes unchanged. Then `show(5)` resolves `resident: true` with no fetch. `prefetch([4])` again posts nothing. `prefetch([1.5])` and `prefetch([length])` throw `InvalidValue` with nothing posted | `stack-view.test.ts` with controlled worker replies, `stack.mjs` for the unchanged bitmap | a prefetch that publishes or moves the shown index, a prefetch that is not kept, a duplicate fetch for a kept index | implementation and integrated browser |
| AC29 | Prefetch on `clear` or `setStack`: with prefetches in flight, `clear()` resolves, the late frames are refused by epoch, and the first `show` after it fetches. After `setStack(new)` no old-epoch prefetched frame is kept. A `show` sent to a worker holding this view's prefetch aborts the prefetch and draws. After `destroy`, `prefetch` throws `InvalidOptions` | `stack-view.test.ts` | a late prefetched frame kept under the new epoch, a cleared view that draws a prefetched frame | implementation |
| AC30 | Prefetch is bounded by the cache budget: with `frameBudgetBytes` holding 8 frames, `prefetch` of 16 indices keeps `cache.pressure` `used` at or below the budget at every reading, the displayed frame stays drawn, and the 8 most recently accepted frames are the kept ones | `stack.mjs --memory` reading `cache.pressure` | an unbounded prefetch, an eviction of the displayed frame | integrated browser |
| AC31 | File VOI LUT: a synthetic frame with an 8-bit VOI LUT item (F-300 AC6's table) is shown with `useFileVoiLut(true)`. `setDisplay` with a window dispatches one `error` event named `voi-lut-active` on the host and the drawn bytes equal F-300 AC6's. `useFileVoiLut(false)` then applies the caller's window with one publish, and `useFileVoiLut(true)` reinstalls the LUT at the next commit of that frame | `stack-view.test.ts` for the event, `stack.mjs` for the bytes | a window silently replacing the LUT, a window applied under the LUT, an unnamed refusal | implementation and integrated browser |

## Approach

- **Slice A, Rust (Claude).** `clearCpuCanvas` and its `Session` method, host test first (AC19 state half). Colour invert in `draw_cpu_rgb` through D-29's existing entry, fixture first with the semantic RED on today's source (AC6 bytes).
- **Slice B, the view (Claude).** `stack-view.ts` and its test: create and destroy, show and supersede with URL affinity, `prefetch`, `useFileVoiLut` and `voi-lut-active`, display coalescing by value, the window-owner flag, refit on a basis change, ratio watch, the presented readback, the transforms and `fitScale`, clear, events, trap. The render worker additions in `stack-render.worker.ts`: the owner flag, refit, readback per `presented`, ring batch, `clear`, the cache-only accept for a prefetched frame (through the existing frame cache path, or one new `Session` method in `session.rs` if none accepts without committing, which the implementer establishes first). AC1 to AC5, AC9, AC13 to AC18, AC21, AC22, AC28, AC29, AC31's event half.
- **Slice C, browser rows (Claude).** Rows in F-300's `packages/core/browser/stack.mjs`, synthetic frames on a local route: AC6 to AC12, AC14, AC16, AC17, AC19, AC20, AC28's bitmap half, AC30, AC31's bytes.
- **Slice D, React (Claude).** `useStackView`, `OcelliStackView`, AC23.
- **Slice E, wiring and documents (Claude).** `stack.mjs` in `examples/folder-viewer/tests/browser/workflow-gate.sh` for both the portable and hosted CPU scopes (routine 21, decided here because no recommendation was recorded), the two bench subjects in `tools/bench/subjects.json`, LLD and README.
- **Slice F, measurement driver (Claude), run by the operator.** `stack.mjs --cine`, resident and cold with prefetch, and `--memory`.

Rejected: rebuilding the camera from page-held zoom and pan, as `examples/folder-viewer/src/page.html:11876-11908` does, a second copy of the mapping. A shared render worker with several sessions, which needs a multi-session render module and is where the shared-display defect would live (D-36). Keeping the incumbent's absolute scale across a resize, which writes library state into the app's display (OQ2). No prefetch call, which leaves the port's first play-through unmeasured (F-306's question). Sizing from `devicePixelContentBoxSize`, because the extent rule exists once in Rust (`extent.rs`). A display object retained by reference.

## Dependencies, write ownership and resources

- Declared: F-300. Source-level: F-299 (frames load by URL, `FrameSource`, A6). F-300's shared pool, aspect forwarding and port scoping (A2, A4, A5), which this story calls and does not write.
- Writes: `crates/ocelli-wasm/src/canvas.rs`, `crates/ocelli-wasm/src/session.rs`, `packages/core/src/stack-view.ts` and test (new), `packages/core/src/stack-render.worker.ts` (F-300's file), `packages/core/browser/stack.mjs` (F-300's file), `packages/core/src/index.ts`, `packages/core/src/options.ts`, `packages/react/src/useStackView.ts`, `OcelliStackView.tsx`, `index.ts` and tests, `scripts/pin_and_size_check.py`, `examples/folder-viewer/tests/browser/workflow-gate.sh`, `tools/bench/subjects.json`, `docs/lld/*.md`, `README.md`.
- Shared with F-302 and F-305, safe order:

| File | Order |
|------|-------|
| `crates/ocelli-wasm/src/session.rs` | F-302 slice A, then F-300's render slice, then F-301 slice A. One writer at a time |
| `packages/core/src/stack-render.worker.ts` | F-300 creates and owns it first, then F-301, then F-302 slice B and F-305 |
| `packages/core/src/stack-view.ts` | F-301 creates, then F-305, then F-302 slice B, never concurrently |
| `packages/react/src/OcelliStackView.tsx`, `index.ts` | F-301, then F-305 |
| `packages/core/browser/stack.mjs` | F-300 creates and owns it first, then F-301, then F-302 slice B and F-305 |
| `packages/core/src/frame-cache.ts` | F-302 only. F-301 calls it unchanged |
| `packages/core/src/viewport.ts` | no writer among the three |
| `scripts/pin_and_size_check.py` | F-299, then F-300, then the others one at a time, this story among them |
| `index.ts`, `options.ts`, `docs/lld/public-api.md` | serial, one story at a time |

- Resources: Chromium from `tools/oracle`'s Playwright install. AC24 and AC25 need the idle equipped Mac.

## Verification and evidence reuse

Focused on this Linux host: `bin/ocelli.sh check ocelli-wasm`, `bin/ocelli.sh test ocelli-wasm`, `npx vitest run packages/core/src/stack-view.test.ts packages/react`, `npm run typecheck`, `npm run lint`, `bin/ocelli.sh wasm`, `node packages/core/browser/stack.mjs` (and `--dpr`, `--dpr-change`, `--session-clear`), `bin/ocelli.sh gate viewer-browser` without equipped mode, `bin/ocelli.sh gate viewer-browser-hosted`, `bin/ocelli.sh gate packages`. Final: the feature profile at integration, the sprint profile at sprint end on the operator's Mac.

Development verification runs on Linux. In `gate corpus` the seven lossy decode-digest rows `syntax/j2k_lossy.dcm`, `j2k_lossy_empty_bot.dcm`, `htj2k_lossy.dcm`, `htj2k_lossy_empty_bot.dcm`, `jpegxl_lossy.dcm`, `jpegxl_lossy_empty_bot.dcm` and `jpegxl_xyb_rgb8.dcm` are named in this story's evidence as a known Linux environment difference and never recorded as a Linux pass. Any other corpus failure blocks.

Mutations, each red then restored: transpose the camera read (AC9), drop the ratio watch (AC12), skip the refit (AC13), coalesce by identity (AC15), apply the facts window at every commit (AC16), skip colour invert (AC6), clear by resize (AC19), remove the canvas in a microtask (AC20), publish a prefetched frame (AC28), keep a late prefetched frame after `setStack` (AC29), apply the window under an installed LUT (AC31).

**AC24, cine, fully specified.**

- Workload: two views side by side in one page, each CSS 512 by 512 at `devicePixelRatio` 2 (bitmap 1024 by 1024), one shared pool of 2 decode workers. Series 1: 100 synthetic 512 by 512 MONOCHROME2 16-bit CT frames with a file window pair, one Part 10 file per frame on a local same-origin route. Series 2: 100 synthetic 128 by 128 PT frames. Run once with series 1 in both views (the target's Split view) and once with series 1 and series 2. Default 128 MiB budget per view, so every frame fits.
- Resident run: a warm pass shows every index once, and the run is invalid unless each timed `show` resolves `resident: true`.
- Cold run with prefetch: each view starts with an empty cache, and after each `show(i)` resolves the driver calls `prefetch([i + 1, i + 2, i + 3, i + 4])`, the target's `PREFETCH = 4`. The run is invalid unless the cache was empty at the start and every index was fetched exactly once.
- Clock: the target's own pacing (`cine.tsx`). A driver on the main thread keeps a due time advancing by 1000/30 ms from `performance.now()`. At each `requestAnimationFrame` it calls `show(i + 1)` on a view only when the due time has passed and that view's previous `show` has resolved.
- Start and end events: start is the `show` call, end is the main thread's receipt of that index's `presented` message, both `performance.now()`.
- Reported: presented per second per view over a 10 s window after a 1 s warm-up, the 50th and 95th percentile show-to-presented latency, the count of long tasks over 50 ms (`PerformanceObserver` `longtask`).
- Threshold: at least 29.5 presented per second per view (295 in 10 s) and a 95th percentile latency at most 33.4 ms, median of three runs.
- Validity: release render module from `bin/ocelli.sh wasm`, Chrome stable at the approved version (`OCELLI_F262_CHROME_VERSION`), page visible and focused, idle host, no other browser tabs. A hidden document, a non-resident `show` or a debug module refuses the observation.
- A miss is recorded and not tuned around. Routine 20 decides the response after it is measured.
- The incumbent's rate on the same workload is a comparison. F-322 measures it on the port using the same presentation rules.
- A Linux run is a development diagnostic and never acceptance.

S53 accepted 15 fps in the observed busy-host run as a 0.1.0
limitation. F-322 in S53.1 owns the original equipped AC24 and AC25
observations and the work required to meet the targets above.

What invalidates evidence: any change to `stack-view.ts`, the render worker, `canvas.rs`, `session.rs` or `cpu.rs`, the module build, or the Chrome version. Completion metadata edits require a fresh verification of the staged tree.

## Boundary and tier

- wasm-bindgen: `ocelli-wasm` only (`clearCpuCanvas`)
- Pixels across the boundary: no. The main thread sends URLs and packed commands and receives facts, the 96-byte readback and ring events.
- Render-loop allocation: none new. `clearCpuCanvas` reuses the bound context. The colour invert runs on the existing prepared RGB scratch, pre-sized by `reserve_rgb_source`.
- unsafe: none
- Tier A (WebGPU): degraded, the CPU raster draws. `drawing` reads `"available"` with `route: "cpu"`, so no GPU claim is made and no tier is resolved.
- Tier B (WebGL2): degraded, the same CPU raster, same honesty.
- Tier C (CPU): full.
- Without `OffscreenCanvas` or module workers: unavailable, refused by name.

## Tests

| Category | What it proves | Where |
|----------|----------------|-------|
| fixture | AC9, AC13, the transform, its inverse and the refit, `docs/lld/viewport.md` and PS3.3 C.7.6.2.1.1 | `packages/core/src/stack-view.test.ts` |
| fixture | AC6, colour invert, PS3.3 C.11.6.1 and D-29 | `crates/ocelli-wasm/src/session.rs` tests |
| unit | AC1 to AC5, AC14, AC15, AC17, AC18, AC21, AC22, AC28, AC29, AC31 event half | `stack-view.test.ts` |
| unit | AC19 state half | `crates/ocelli-wasm/src/canvas.rs` tests |
| unit | AC23 | `packages/react/src/OcelliStackView.test.tsx` |
| browser | AC6 to AC12, AC14, AC16, AC17, AC19, AC20, AC28 bitmap half, AC30, AC31 bytes, with AC10 citing PS3.3 10.7.1.3 | `packages/core/browser/stack.mjs` |
| bench | AC24 resident and cold with prefetch, AC25 | `stack.mjs --cine`, `--memory`, `tools/bench/subjects.json` |
| size | AC26 | `bin/ocelli.sh wasm` |

## Parity surface covered

Appendix B "Viewport types", STACK: a drawing stack surface in the browser on the CPU route. The oracle's rows cover the local route, so the browser digests here are fixture evidence, not oracle evidence.

## Deviations

D-36: one render worker per view with a shared decode pool, against HLD sections 9 and 24's one render worker owning every OffscreenCanvas. Raised with F-300, written to `docs/hld/DEVIATIONS.md` at approval. F-300 owns the pool and the port routing, this story owns the view that starts one render worker per view.

## LLD impact

`docs/lld/public-api.md` (a "Stack view" section with `prefetch` and `useFileVoiLut`, the render worker protocol additions, and "Scene and stack viewport" saying which surface draws, under D-36), `docs/lld/viewport.md` (`clearCpuCanvas`, the readback per presented, the refit rule, RGB invert), `docs/lld/feature-availability.md` (three tier rows), `docs/lld/typescript-packaging.md` (React exports), `docs/lld/benchmarks.md` (two subjects).

## User-facing documentation impact

README: "Draw a stack in your page" with the module URLs and `useStackView`. `use.html` and `more.html`: a library surface row for the drawing stack view, marked as a library feature the folder viewer does not use.

## Open questions

### Answered by the operator, 2026-12-08, S52 design round ("Accept all recommendations")

- **OQ1, one render worker per view against HLD sections 9 and 24.** Answer: option (a), one render worker per view with a shared decode pool, recorded as D-36. What it changed: what-the-specification item 3 and the Deviations section cite D-36, `StackViewOptions` takes F-300's shared `StackDecodePool` and reads its render module from it, and A2, A4 and A5 are F-300's scope, cited here and written there.
- **OQ2, zoom across a resize.** Answer: option (a), zoom stays relative to fit, so a resized panel refits. What it changed: item 6 states the rule as decided, AC13's expected value `(210, 45)` is fixed, and the guide (F-306) tells a port that wants the incumbent's absolute scale to recompute zoom from `fitScale()` on `viewport.resized`.
- **Frame selection, F-299's question.** Answer: an explicit `{ url, frame }`, 0-based. What it changed: `StackEntry` is F-299's `FrameSource`, and `show` routes by URL so every frame of one file reuses one staged body.
- **Prefetch, F-306's question.** Answer: option (a), this story adds `view.prefetch(indices)`. What it changed: item 12, the API, the routing and ownership rows, AC28 to AC30, AC24's cold run with prefetch, slice B, and the estimate (about 1 day).
- **A window on a VOI LUT frame, F-300's Open question 4.** Answer: option (a), refused by name with a call that drops the file's LUT. What it changed: item 13, `useFileVoiLut`, the `voi-lut-active` event, A8 and AC31.
- **Implementers.** Every slice is implemented by a Claude agent and every change is reviewed by a separate Claude agent who is not its author, no GLM. Slice E moved from GLM to Claude.

### Answered earlier, reused

- R3 OQ1, the name: `StackView` (INDEX routine 17, operator 2026-12-03).
- R3 OQ2, keep `OcelliViewport` and add `OcelliStackView` (routine 18).
- R3 OQ3, units: the guide converts, plus `fitScale()` (routine 19).
- R3 OQ4, a cine miss: decided after AC24 measures (routine 20).
- R3 OQ5, the gate arm: no recommendation was recorded, so this plan chooses `workflow-gate.sh` in both browser scopes (routine 21 delegated it).
- R3 OQ6, frame budget: 256 MiB per view for the port, measured (routine 22). The library default stays 128 MiB.
- R3 OQ7, colour with a window pair: shown as stored (operator decision 4). Invert on colour follows the incumbent and D-29 (decision 8 above).
- VOI arithmetic follows the file's function, LINEAR default (operator decision 1).

### Implementation note after review pass 1

Made at the sprint lead's instruction on 2026-12-09, after `.claude/reviews/F-301-impl-pass-1.md` (N3).

- **AC26 names three exports.** `VOLUME_EXPORTS` gains `clearCpuCanvas` for clear, `cache_frame` for the prefetch's cache-only accept, which is slice B's one new `Session` method, and `set_colour_invert`. The last one makes colour invert an opt-in that is off by default, which the stack render worker turns on at bind, so the folder viewer's remote route keeps drawing colour as stored when an earlier MONOCHROME1 frame left the invert set. Each returns a code and never a pixel. `guard_census.py --record` wrote no file.
