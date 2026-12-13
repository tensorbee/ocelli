# F-300, Shipped workers and image facts

**Status**: approved
**Epic ref**: E17.7
**Sprint**: S52
**Estimate**: 2w in the backlog. Re-sized at design to 12.5 to 15.5 days, provisional, kept whole by the operator, see "Re-measured" below
**Implementer**: a Claude agent for every slice, including the URL fetch handler slice that routine decision 9 places here. Every change is reviewed by a separate Claude agent who is not its author (operator, 2026-12-08, S52 design round, no GLM).
**Earlier draft**: `.claude/scratch/s50-designs/R2.md`, read on `sprint/s49` at `c0f27333`. Every reference below was re-read on `sprint/s52` at `7b70c908`.

## Normative source, transcribed

### HLD section 9, `docs/hld/07-concurrency-and-typescript.md`

> **Start single-threaded per worker.** N decode workers, each holding its own WebAssembly instance, one render worker owning the GPUDevice and every OffscreenCanvas, the main thread doing DOM, events and tool UI. No SharedArrayBuffer, no wasm-bindgen-rayon, no nightly toolchain.

Semicolons in the HLD prose quoted in this plan are rendered as commas, because `.claude/plans/` is prose-checked. Nothing else is changed.

### HLD section 24, `docs/hld/21-worker-protocol.md`

```text
main -> decode : { kind:'decode', seriesId, frameIndex, buffer } [transfer]
decode -> render : { kind:'frame', frameId, buffer, meta } [transfer]
main -> render : { kind:'commands', buffer } [transfer]
render -> main : drained event ring [copy]
// Always transfer, never copy:
// worker.postMessage(msg, [msg.buffer]);
```

> Three roles: the main thread, N decode workers each with its own WebAssembly instance, and one render worker owning the GPUDevice and every OffscreenCanvas. Decode workers never touch the GPU, the render worker never decodes.

D-34 already amends the decode line: F-202 "stages the body once per displayed instance, runs the bounded parse once at stage time, keeps the parsed attributes and sends frame indexes afterwards".

### HLD section 18, `docs/hld/15-lut-chain.md`

| Stage | From to | Source |
|----|----|----|
| 1\. Modality LUT | Stored to Modality | Rescale slope/intercept, or a Modality LUT Sequence which takes precedence |
| 2\. VOI LUT | Modality to Display | Window centre/width with a function, or a VOI LUT Sequence |
| 3\. Presentation LUT | Display to Display | Identity or INVERSE, presentation state may override |
| 4\. Palette / ICC | Display to RGB | Palette colour LUT, or the display colour pipeline |

Section 18.1:

```rust
pub fn modality(sv: Stored, slope: f32, intercept: f32) -> Modality {
    Modality(sv.0 * slope + intercept)
}
```

> *If a Modality LUT Sequence is present it wins over slope and intercept. PET SUV is a separate path and needs the radiopharmaceutical sequence, do not fold it in here.*

Section 18.2, LINEAR_EXACT, character for character:

```text
// PS3.3 C.11.2.1.3.2 -- LINEAR_EXACT. Requires w > 0.
// x <= c - w/2 -> ymin
// x > c + w/2 -> ymax
// else y = ((x - c) / w + 0.5) * (ymax - ymin) + ymin
```

### Decisions, `docs/hld/11-decision-log.md`

| # | Decision |
|---|----------|
| D2 | wasm-bindgen in one crate only |
| D3 | Pixels never cross the boundary. "Decode in wasm, render in JS. The main architectural gain" |
| D5 | Single-threaded, one instance per worker |

### The incumbent, read-only from the target's vendored MIT bundles

`dicom-tools/src/dicom_tools/viewer/static/vendor/cornerstoneWADOImageLoader-4.1.5/cornerstoneWADOImageLoader.min.js`, the image record, quoted as data:

```text
A.color&&(A.windowWidth=255,A.windowCenter=127),void 0===A.windowCenter||void 0===A.windowWidth){var C=A.maxPixelValue*A.slope+A.intercept,L=A.minPixelValue*A.slope+A.intercept;A.windowWidth=C-L,A.windowCenter=(C+L)/2}
```

`minPixelValue` and `maxPixelValue` are the stored extremes over every stored value of the frame. The same bundle sets `A.voiLUT=w.voiLUTSequence[0]` and `A.modalityLUT=y.modalityLUTSequence[0]` unless the SOP Class is `1.2.840.10008.5.1.4.1.1.12.1` or `1.2.840.10008.5.1.4.1.1.12.2.1`.

`dicom-tools/src/dicom_tools/viewer/static/vendor/cornerstone-2.6.1.min.js`, the LUT builders, quoted as data:

```text
wt=function(e,t,r){return r?(a=(n=r).lut[0],i=n.lut[n.lut.length-1],o=n.firstValueMapped+n.lut.length,function(e){return e<n.firstValueMapped?a:o<=e?i:n.lut[e]}):(l=e,s=t,function(e){return e*l+s})
xt=function(e,t,r,n){return r?(a=r,i=n,o=Math.max.apply(Math,bt(a.lut)).toString(2).length-8,l=a.lut[0]>>o,s=a.lut[a.lut.length-1]>>o,u=a.firstValueMapped+a.lut.length-1,function(e){return e<a.firstValueMapped?l:u<=e?s:i?a.lut[Math.round(e)-a.firstValueMapped]>>o:a.lut[e-a.firstValueMapped]>>o}):(d=e,m=t,function(e){return 255*((e-m)/d+.5)})
```

The table is a `Uint8ClampedArray`, so each entry is clamped to 0 to 255 and rounded half to even.

## What the specification does not cover

1. **How the packaged workers reach `@ocelli/wasm`.** `@ocelli/core` imports no wasm glue statically, the precedent stated at `packages/core/src/video.worker.ts:11-12`. The caller names both module URLs.
2. **How many canvases a render worker owns.** HLD section 9 and 24 give one render worker owning every OffscreenCanvas. The render module's session is one `thread_local` singleton per instance (`crates/ocelli-wasm/src/session.rs:1910-1914`), and `bindCpuCanvas` (`canvas.rs:2610`) binds one canvas to it. So one packaged render worker draws one canvas. Two views use two render workers and one shared decode pool, which departs from sections 9 and 24 and is deviation D-36 (Open question 2, answered).
3. **The range window's arithmetic.** The incumbent rescales the stored extremes. This plan takes the minimum and maximum over the post-modality values instead, which equals the incumbent for a positive slope and stays a valid window for a negative slope, where the incumbent's `C-L` is a negative width. The window is drawn LINEAR_EXACT, `window_source` 3, because it is a computed window and not the file's, the same rule the automatic window follows.
4. **The facts record's new codes.** The record stays 76 bytes. `window_source` 3 is the range window, 4 is reserved for F-303, 5 is a VOI LUT Sequence item governing stage 2.
5. **Which wins when a frame carries a window pair and a VOI LUT item.** The item, as `ocelli_dicom::open_frame`'s `window_of` already decides (`crates/ocelli-dicom/src/frame_open.rs:884-918`) and as the incumbent's `xt` decides.
6. **How a VOI LUT item's output maps to display bytes on the CPU raster.** `VoiTransform::output_range` gives PS3.3 C.11.2.1.1's `0 ..= 2^bits - 1`, but no CPU raster consumer scales it to bytes today: `preset_index` calls `display_index(display, 255)` (`crates/ocelli-render/src/colour.rs:461-467`), which clamps every 16-bit output above 255 to white. The incumbent shifts right by the bit length of the largest entry minus 8. Decided by the operator (Open question 1): DICOM's declared output range, `byte = round(v * 255 / (2^bits - 1))`, written once in `colour.rs`.
7. **Three incumbent behaviours this plan does not copy, under the operator's 2026-12-03 decision 1 to follow DICOM.** (a) The incumbent's Modality LUT indexes `n.lut[e]` without subtracting the first mapped value, PS3.3 C.11.1.1.1 subtracts it. (b) The incumbent rounds a fractional modality value with `Math.round` before a VOI LUT lookup, `LutDescriptor::lookup_index` takes the entry at or below (`crates/ocelli-pixel/src/lut.rs:185-188`). (c) With a Modality LUT and no window pair the incumbent's range window rescales the stored extremes with slope 1, this plan ranges over the LUT's output. The migration guide, F-306, lists all three.
8. **The default-window rule a frame without a pair gets.** Not specified by DICOM. Decided by the operator (Open question 3): the library default stays `"auto"`, and the port sets `defaultWindow: "range"`.
9. **Whether a window command may replace an installed VOI LUT.** `Presentation::set_window` refuses `Sequence` while stage 2 is a LUT (`crates/ocelli-viewport/src/presentation.rs:92-110`). This plan keeps that refusal, the operator's answer to Open question 4. F-301 surfaces it by name and offers the call that drops the file's LUT, which reaches `accept_voi_lut(enable 0)`. Amended 2026-12-09, operator: the folder viewer also surfaces it by name, refusing the W/L tool, a window drag, presets and window overrides with `voi-lut-active` while the table governs, and offers no call that drops the table.

## Problem and reproducer

A page that installs the three tarballs cannot draw a still DICOM frame without writing the folder viewer's two workers itself. `@ocelli/core`'s `dist` carries only `video.worker.js` and `video-folder.worker.js`. The 76-byte facts record is documented only inside `examples/folder-viewer/src/decode-worker.js:143-152` and parsed at `:611-680`. The remote decode route refuses a Modality LUT Sequence and a VOI LUT Sequence by name (`crates/ocelli-wasm/src/remote.rs:387-396`) and records a refused automatic window as `window_source` 2 with centre and width 0 (`remote.rs:1322-1373`). The incumbent displays all three. Inventory needs 2, 9, 12 and 19.

### Re-measured on `sprint/s52` at `7b70c908`, what changed since R2

- Nothing in this story was built in S50 or S51. `packages/core/src` has no stack worker, no `frame-facts.ts` and no `stack-workers.ts`. `packages/core/browser` holds only `readme.mjs` and `video.mjs`.
- `remote.rs` grew from 2,717 to 3,241 lines. The refusals moved from `:354-361` to `resolve_frame_metadata` at `:387-396`, now resolved once at stage into `FrameMetadataCache` (`:382`) and replayed per frame (`:1242`). `stage_body` is at `:717`, `decode_staged` at `:1195`, `write_facts` at `:2194`, the export module at `:2304`.
- The folder viewer's workers grew (decode 1,378 lines, render 2,289). They already admit `window_source` 2: `decode-worker.js:655` refuses `windowSource > 2`, `render-worker.js:1311` admits 0, 1 and 2. So `remote.rs:55-58`'s sentence that the workers "still refuse `window_source` 2" is stale, finding 12 of the S50 index, still unfixed.
- `ocelli-pixel`'s automatic window gained `Constant` and `Background` bases (`crates/ocelli-pixel/src/auto_window.rs:103-120`), so it refuses far less often. On the remote route a refusal now comes mainly from an unreadable padding range, PS3.3 C.7.5.1.1.2.
- New finding, item 6 above: no CPU raster consumer scales a VOI LUT item's declared range to bytes.
- New finding, item 2 above: the render session is a per-instance singleton, so two views mean two render workers, D-36.
- New at the design round: F-301's assumptions A2 (a decode pool shared by views, a render worker per view), A4 (the display aspect record forwarded to the render worker) and A5 (a decode worker knowing which view a staged body serves) are in this story's scope, items 10 to 12 below, so each lives in exactly one plan.
- The draft's lifted function names moved. Decode: `guarded` `:380`, `takeTrap` `:398`, `ensureInstance` `:435`, `parseFactsRecord` `:611`, `runStage` `:891`, `runRelease` `:1010`, `runDecode` `:1041`. Render: `ensureInstance` `:644`, `applyPackedBatch` `:879`, `runResize` `:1072`, `validateFacts` `:1283`, `drainRing` `:1400`, `runStage` `:1495`, `runShow` `:1570`, `runSettle` `:1796`, `commitHeld` `:1939`.
- Size: R2 said 9 to 12 days. This plan adds the VOI LUT byte scaling (about 1 day), two public `ocelli-dicom` LUT resolvers the draft assumed existed (half a day), the URL fetch handler slice routine decision 9 moved here from F-299 (about 1 day), and at the design round the shared pool with per-view render ports, the aspect forwarding and the port-scoped release (about 1.5 days together). 12.5 to 15.5 days against the backlog's 10, kept whole by the operator's answer to Open question 5.

## Scope, API and compatibility

In scope:

1. **Two worker modules in `@ocelli/core`**, built by the existing `tsc --build` into `dist` beside `video.worker.js`: `packages/core/src/stack-decode.worker.ts` and `stack-render.worker.ts`. Ports of the folder viewer's workers reduced to a stack view's needs, not copies. Lifted by name: decode `ensureInstance`, `guarded`, `takeTrap`, `runStage` without the waveform and preset branches, `runRelease`, `runDecode` without the waveform branch and keeping the F-247 mask hop. Render `ensureInstance` with its one `set_frame_budget`, the bind half of `runStage` (`bindCpuCanvas`), `runShow` (`show_resident`), `commitHeld` (`writeStack`, `acceptTransferredFrame`), the publisher choice of `runSettle` (`publishCpuCanvas` monochrome, `publishCpuColor(1)` RGB), `runResize`, `drainRing`, `applyPackedBatch`. Not lifted: the intent and settle handshake, waveform, ECG, interpolation trial, metadata sheet and test probes. Both import library modules relatively (`./bulk.js`, `./frame-cache.js`, `./commands.js`, `./panic.js`, `./frame-facts.js`), never a `/lib/` URL. Neither builds a view over wasm memory.
2. **A public `FrameFacts` record and reader**, `packages/core/src/frame-facts.ts`, with offsets generated from Rust: `crates/ocelli-wasm/tests/facts_typegen.rs` writes `packages/core/src/facts.generated.ts` from `mod facts` (`remote.rs:156-174`) and `FACTS_BYTES` (`:102`) and compares byte for byte, the pattern of `crates/ocelli-viewport/tests/typegen.rs`.
3. **Modality LUT Sequence on the remote route.** A new public resolver `ocelli_dicom::frame_modality_lut(multi, frame, signed)` returns the item's `LutDescriptor` through `frame_open`'s existing `optional_lut` (`frame_open.rs:1279`), moved to be shared rather than copied. Stage 1 then builds `ModalityTransform::new(Some(lut), ..)`, so samples leave the decode module already through the table and the facts window is in its output units. No LUT formula is written in `ocelli-wasm`.
4. **VOI LUT Sequence on the remote route and the render session.** `ocelli_dicom::frame_voi_lut(multi, frame, signed)` returns the selected item. The decode module writes it into a wire buffer pre-sized at stage from the largest item, the frame message carries it as its own transferred field beside F-247's `mask`, and the render session installs it through `accept_voi_lut`, modelled on `accept_presentation_mask` (`session.rs:611`, export `:2133`). `ocelli-viewport`'s `Presentation` gains `install_voi_lut` and `remove_voi_lut`. Stage 2 output reaches bytes through DICOM's declared output range, `round(v * 255 / (2^bits - 1))`, the operator's answer to Open question 1, written once in `ocelli-render/src/colour.rs`.
5. **The range window** for a monochrome frame whose automatic window refuses, and for every pair-less frame under the `range` rule: `ocelli_pixel::range_window`, `window_source` 3, LINEAR_EXACT. A constant frame records 2, because LINEAR_EXACT needs `w > 0`.
6. **A window-rule export with its final shape**, `set_window_rules`, five parameters, so its shape never changes after publication (routine decision 25). F-300 accepts `pt_enabled` 0 only and answers 0, refused, for 1 until F-303.
7. **Modality as text**, `stage_modality()`, because the record has no free field and F-303 and the guide need it.
8. **The URL fetch handler slice**, specified in `.claude/plans/F-299-design.md` and written here in `stack-decode.worker.ts` by routine decision 9. Its acceptance rows are F-299's.
9. **Folder viewer admission** (amended 2026-12-09, operator): its workers admit code 3 and code 5, draw a code 5 frame through its VOI LUT item's table, and draw Modality LUT frames that the decode module now resolves. The decode worker carries the item's wire as `voiLut` on the frame message, the render worker installs it through `accept_voi_lut(enable 1)` after the commit, and a record and wire that disagree, or a table the session refuses, refuse the frame as `voi-lut`. While the table governs, the page refuses window controls with `voi-lut-active`, and pan, zoom, rotate, flip and invert still apply.
10. **One decode pool shared by views, a render worker per view (D-36, F-301's A2).** `openStackDecodePool` opens the pool once for the page. Each view's render worker is started from `stack-render.worker.js` and connected to the pool by `connectStackRenderWorker`, which creates one `MessageChannel` per decode worker, transfers one end to the render worker and tags the other with a port id. Frames for a view travel only on that view's ports.
11. **The display aspect record (F-301's A4).** The decode worker forwards the display aspect record (`readDisplayAspectRecord`, `packages/core/src/bulk.ts:709-718`) on each frame message, and the render worker commits through `apply_frame_commands_with_aspect`, as the folder viewer does (`examples/folder-viewer/src/render-worker.js:696-710`). No aspect arithmetic is written in TypeScript.
12. **Port scoping in the decode worker (F-301's A5).** A decode worker records the set of ports its staged body has served. A `release` tagged with a port removes that port and calls `release_body` only when the set becomes empty. A newer `fetch` aborts an older one only when both came from the same port. A `fetch` from another port waits for the one in flight to settle, so one view never aborts another view's request. An untagged `release` is the page-level purge F-302's `releaseBodies()` sends.

Non-goals: GPU drawing on tiers A and B (operator Option A), WADO-RS multipart through the packaged worker beyond the F-202 stage message it keeps, the Presentation LUT Sequence, moving the folder viewer onto the packaged workers (routine decision 15, a later story), the PET window (F-303), drawing into an element and the view's public calls (F-301), a render module holding several sessions (rejected under D-36).

### Public TypeScript, `@ocelli/core`

```ts
// packages/core/src/frame-facts.ts
export const FRAME_FACTS_BYTES: 76                       // from facts.generated.ts
export type FrameKind = "monochrome" | "rgb"
export type FrameWindowSource =
  | "file"        // 0, the frame's own pair, index in fileIndex
  | "auto"        // 1, the automatic LINEAR_EXACT window, docs/lld/pixel-pipeline.md
  | "none"        // 2, no window could be formed, colour frames also read "none"
  | "range"       // 3, max - min over the post-modality samples
  | "percentile"  // 4, F-303
  | "voi-lut"     // 5, the frame's VOI LUT Sequence item governs stage 2
export interface FrameWindow {
  readonly center: number
  readonly width: number
  readonly fn: "linear" | "linear_exact" | "sigmoid"
  readonly source: "file" | "auto" | "range" | "percentile"
  readonly fileIndex: number | null       // null unless source is "file"
}
export interface FrameFacts {
  readonly kind: FrameKind
  readonly columns: number
  readonly rows: number
  readonly frames: number
  readonly window: FrameWindow | null     // null for "none" and "voi-lut"
  readonly windowSource: FrameWindowSource
  readonly monochrome1: boolean
  readonly icc: "none" | "applied" | "unsupported"
  readonly presentation: string           // F-247 notice token
  readonly content: bigint                // u64 content id, offset 52
}
export function readFrameFacts(record: ArrayBuffer | Uint8Array): FrameFacts | null
```

`readFrameFacts` returns null for a record that is not 76 bytes or fails the folder viewer's validation rules (`decode-worker.js:611-680`), extended to codes 0 to 5 with 4 refused until F-303. It never throws, the `readViewportState` convention (`packages/core/src/viewport.ts:210`). A colour frame's zero window reads `windowSource: "none"`, `window: null`.

```ts
// packages/core/src/stack-workers.ts
export interface StackModuleUrls {
  readonly render: string   // URL of @ocelli/wasm dist/ocelli_wasm.js, same-origin
  readonly decode: string   // URL of @ocelli/wasm dist/decode/ocelli_wasm.js, same-origin
}
export type DefaultWindowRule = "auto" | "range"
export interface StackWorkerOptions {
  readonly modules: StackModuleUrls
  readonly decodeWorkers?: number             // integer 1 to 4, default min(hardwareConcurrency || 1, 4)
  readonly defaultWindow?: DefaultWindowRule  // default "auto". The port sets "range", operator 2026-12-08
  readonly decodeWorker?: (index: number) => Worker
}
export interface StackDecodePool {            // one per page, shared by every view, D-36
  readonly modules: StackModuleUrls           // the render URL is what each view's render worker loads
  readonly size: number                       // decode workers in the pool
  close(): void                               // terminates the decode workers. Views are the caller's
}
export function openStackDecodePool(owner: object, options: StackWorkerOptions): StackDecodePool

// internal to @ocelli/core, not exported from index.ts, used by F-301's view and this story's tests
export function startStackRenderWorker(pool: StackDecodePool, factory?: () => Worker): Worker
export function connectStackRenderWorker(pool: StackDecodePool, render: Worker): StackPoolLink
interface StackPoolLink { readonly portId: number; disconnect(): void }
```

`StackWorkerOptions` and `StackModuleUrls` join `OPTION_KEY_LISTS` (`packages/core/src/options.ts:272`), so an unknown key throws before any worker starts. The ceiling of 4 is below `MAX_DECODE_WORKERS` 8 (`pool.ts:10`) because the incumbent caps at 4 (inventory section 2). The pool opens through `openDecodePool` (`pool.ts:39`), whose `start` constructs `new Worker(new URL("./stack-decode.worker.js", import.meta.url), { type: "module" })` unless `decodeWorker` is given, the `video.ts:3256` pattern. `startStackRenderWorker` constructs `new Worker(new URL("./stack-render.worker.js", import.meta.url), { type: "module" })` unless a factory is given, and hands it `pool.modules.render`. F-301's `createStackView` calls it once per view, then `connectStackRenderWorker`. F-299 adds `fetch?: StackFetchOptions`, F-302 adds `releaseBodies()` to `StackDecodePool`, F-303 adds `ptWindow`. The worker message protocol is internal, documented in `docs/lld/public-api.md` for reviewers and not exported, so F-301 may extend it.

### Rust

```rust
// ocelli-dicom, frame_presentation.rs, beside frame_has_modality_lut_sequence
pub fn frame_modality_lut(multi: &MultiframeMetadata<'_>, frame: usize, signed: bool)
    -> Result<Option<LutDescriptor>, FramePresentationError>;
pub fn frame_voi_lut(multi: &MultiframeMetadata<'_>, frame: usize, signed: bool)
    -> Result<Option<LutDescriptor>, FramePresentationError>;

// ocelli-pixel, range_window.rs, new
pub struct RangeWindow { pub center: f32, pub width: f32 }
pub enum RangeWindowError { Empty, NonFinite, Constant }
pub fn range_window(stored: &[Stored], modality: &ModalityTransform)
    -> Result<RangeWindow, RangeWindowError>;

// ocelli-viewport, Presentation
pub fn install_voi_lut(&mut self, lut: LutDescriptor) -> Result<(), PresentationError>;
pub fn remove_voi_lut(&mut self, center: f32, width: f32, function: VoiFunction)
    -> Result<(), PresentationError>;

// ocelli-wasm decode module, remote.rs exports
#[wasm_bindgen(js_name = set_window_rules)]
pub fn set_window_rules(default_rule: u32, pt_enabled: u32, pt_upper: f64,
                        pt_sample_target: u32, pt_min_count: u32) -> u32;
#[wasm_bindgen(js_name = stage_modality)] pub fn stage_modality() -> Result<String, String>;
#[wasm_bindgen(js_name = voi_lut_ptr)]    pub fn voi_lut_ptr() -> u32;
#[wasm_bindgen(js_name = voi_lut_len)]    pub fn voi_lut_len() -> u32;

// ocelli-wasm render module, session.rs export
#[wasm_bindgen(js_name = accept_voi_lut)]
pub fn accept_voi_lut(ticket: u32, len: u32, enable: u32, index: u32, epoch: u32, content: u64) -> u32;
```

`range_window` reads `modality.apply` of every stored sample, the same values stage 1 writes, keeps the minimum and maximum, and computes `width = max - min` and `center = min + width / 2` in `f64` from the two `f32` extremes through `f64::from`, narrowed once with a checked helper, so no `as` cast appears.

The VOI LUT wire, little-endian, 16-byte header then `n` values: `[u32 declared_entry_count][i32 first_mapped][u32 bits][u32 n][f32; n]`. `declared_entry_count` 0 means 65,536, PS3.3 C.11.2.1.1. The values are `LutDescriptor::values()`, so the render side rebuilds through `LutDescriptor::new` and no integer cast appears. Largest wire 262,160 bytes, reserved once at the first decode of an instance that carries an item, the F-247 mask wire's rule (`remote.rs:1396-1418`).

`set_window_rules` answers 1 and stores the rules for every later `decode_staged` of the instance, or 0 and changes nothing for a `default_rule` other than 0 (auto) or 1 (range), or any `pt_enabled` other than 0 in this story.

Compatibility: the record is still 76 bytes. `stage_body` and every existing export keep their shape. The folder viewer never selects the range rule, so code 3 reaches it only from a refused automatic window, and its display of that frame improves from blank to the range. The facts typegen replaces the folder viewer's hand-restated offsets only in the package, the folder viewer keeps its own reader (routine decision 15).

## Consumer and provider map

| Consumer / entry point | Concrete provider | Caller context / policy | Observable output |
|------------------------|-------------------|-------------------------|-------------------|
| F-301 stack view | `openStackDecodePool` once per page, `startStackRenderWorker` and `connectStackRenderWorker` per view | module URLs from the caller, one render worker per view and one shared pool, D-36 | frames on that view's ports only |
| packaged decode worker | `stage_body`, F-299's `stage_part10`, `decode_staged`, `stage_modality`, `voi_lut_ptr`, `mask_ptr`, the display aspect record | rules from `set_window_rules` at instance start, the requesting port recorded per staged body | frame, facts, aspect, optional VOI LUT and mask on the requesting port only |
| packaged render worker | `acceptTransferredFrame`, `apply_frame_commands_with_aspect`, `accept_voi_lut`, `accept_presentation_mask`, the CPU publishers | publish after each accepted commit or batch | canvas bitmap, 96-byte readback, ring events |
| F-301, F-303, F-304, F-306 | `readFrameFacts` | null on a bad record | `FrameFacts` |
| CPU raster, `write_mono` (`crates/ocelli-render/src/cpu.rs:815-848`) | `preset_index` and `display_index` in `colour.rs` | a LUT chain scales by the declared output range, a window chain is unchanged | display bytes |
| folder viewer workers, consumers of the decode module and `accept_voi_lut` (amended 2026-12-09, operator) | the same decode exports, `voi_lut_ptr` and `voi_lut_len`, and the render module's `accept_voi_lut` | admit 3 and 5, draw a code 5 frame through its table, draw Modality LUT frames, refuse window controls on a code 5 frame with `voi-lut-active` | display instead of refusal for 3, 5 and Modality LUT, `voi-lut` on a record and wire mismatch, a glue without `accept_voi_lut`, or a refused table |
| `open_frame` local route, unchanged consumer | `optional_lut` moved, same arithmetic | unchanged | byte-identical |

The decode module owns the window choice per frame. The caller owns default versus current window. The render session owns whether stage 2 is a LUT.

## State transitions and invariants

| Entry point / starting state | Input or event | Resulting state and output | Refusal and preserved state |
|------------------------------|----------------|----------------------------|-----------------------------|
| render session, window chain W | `accept_voi_lut(enable 1)` naming the displayed frame | stage 2 becomes the LUT, W is kept as the session's `window_under_lut`, redraw | stale index, epoch or content refuses `Stale`, consumes the slot, chain unchanged, the mask precedent `session.rs:631-640` |
| LUT installed | `SetWindow` in a batch | the batch is refused whole by `applyPackedBatch`'s applied-count rule | LUT and readback centre and width unchanged |
| LUT installed | `accept_voi_lut(enable 0)` naming the displayed frame | `remove_voi_lut` restores `window_under_lut`, the frame's cache entry drops its table, redraw | an identity that does not name the displayed frame refuses `Stale`, consumes the slot, the LUT stays |
| LUT installed for frame A | commit of frame B | the session drops A's LUT at the commit and restores W, B's own LUT, if any, arrives by `accept_voi_lut` after it | A's LUT never draws B, with no worker message |
| snapshot taken over A's LUT | `restore_snapshot` | the record carries A's identity and W. A displayed: A's LUT installs, bound to A, kept on A's entry. Otherwise the LUT is stripped and W takes its place | a LUT with no binding is never installed: stripped to the window on screen, or the restore refuses |
| LUT for A, kept on A's cache entry | resident show of A | the session reinstalls A's own LUT from the entry, keeping W | a shown frame with no LUT draws through W |
| LUT for A | frame B with its own LUT | B's LUT replaces A's, `window_under_lut` keeps W | A's LUT never draws B |
| decode instance, rules default | a pair-less monochrome frame whose automatic window refuses | `window_source` 3, LINEAR_EXACT, range values | a constant frame records 2 |
| rules `range` | a frame with a pair | `window_source` 0 | the rule never overrides the file's pair |
| any | `set_window_rules` refused | answers 0 | previous rules kept |
| decode worker | trap | answers every later message with the trap, calls no export (`decode-worker.js:398-415`) | render worker keeps its last frame, the caller respawns |
| decode worker, body staged for ports A and B | `release` tagged A | A removed from the set, body kept, B's frames still decode without a fetch | none |
| decode worker, body staged for port B only | `release` tagged B | `release_body` answers 1, nothing staged | none |
| decode worker, A's fetch in flight | `fetch` from port B | B waits, A's request completes and posts on A's port only, then B's runs | nothing aborted across ports |
| any | untagged `release` (F-302's `releaseBodies`) | body released whatever the port set | none |

Invariants spanning consumers: a published bitmap is drawn by exactly the stage 2 the committed frame's facts name. A frame is posted only on the port that requested it, so one view never commits another view's frame.

## Ownership, commit and recovery

| Resource or visible state | Acquired or staged by | Lifetime identity | Observable commit point | Failure and duplicate-operation behavior |
|---------------------------|-----------------------|-------------------|-------------------------|------------------------------------------|
| decode instance | first message in a decode worker | worker | `glue.default()` resolves | load failure answers `CoreLoadFailed` and stays retryable |
| VOI LUT wire | `decode_staged` | staged instance plus frame | `accept_voi_lut` answers 1 | stale identity refuses and consumes the slot, a second identical accept installs the same table, no-op for the bitmap |
| render bitmap | `bindCpuCanvas` once per worker | worker | `publishCpu*` returns | a refused publish keeps the last frame |
| window rules | `set_window_rules` | decode instance | answer 1 | a refused call keeps the previous rules, a repeated identical call answers 1 and changes nothing |

A failure after staging the LUT slot and before `accept_voi_lut` leaves the last published bitmap and its chain in place. Valid draw, then a stale LUT accept, then a valid accept is AC8's sequence.

## Numbered acceptance inventory

Fixture values are hand-computed here from PS3.3, never from code.

| ID | Trigger and expected behavior | Test / observation | Wrong implementation rejected | Evidence stage / owner |
|----|-------------------------------|--------------------|-------------------------------|------------------------|
| AC1 | `range_window` over stored `[0, 100, 4094, 4095]`, slope 1, intercept -1024 (PS3.3 C.11.1): values `[-1024, -924, 3070, 3071]`, `width 4095`, `center 1023.5`. Drawn LINEAR_EXACT (C.11.2.1.3.2), 0 to 255: `-1024` gives 0 (`-1024 <= -1024`), `3071` gives 255 (else arm, `(2047.5 / 4095 + 0.5) * 255 = 255`), `-924` gives `6.2271062...`, `3070` gives `254.9377289...` | `crates/ocelli-pixel/tests/range_window.rs`, new | LINEAR at the same pair gives `3070` exactly 255 and `-924` `6.2286272...`. Extremes taken before the rescale. A width of `max - min + 1` | implementation, Claude |
| AC2 | Stored `[0, 10]`, slope -2, intercept 100: values `[100, 80]`, `width 20`, `center 90`. Empty, any non-finite value, and a constant slice refuse `Empty`, `NonFinite`, `Constant` | same | The incumbent's stored-extreme rescale, `width -20`. A width-0 window passed on | implementation, Claude |
| AC3 | A synthetic monochrome frame with no pair and an unreadable padding range (the implementer names the exact attribute shape `prepare_instance` refuses, PS3.3 C.7.5.1.1.2) records `window_source` 3, LINEAR_EXACT, the range values. The stale sentence at `remote.rs:55-58` is corrected in the same change | `crates/ocelli-wasm/tests/remote_independent.rs` | The refusal left at code 2, or range applied to a frame with a pair | implementation, Claude |
| AC4 | `set_window_rules(1, 0, 0, 0, 0)` makes a pair-less frame with a valid automatic window record 3, and a frame with a pair still 0. `set_window_rules(2, ..)` and `(0, 1, ..)` answer 0 and the next decode uses the previous rules | same | The rule overriding the file's pair. A refused call that half-applies | implementation, Claude |
| AC5 | Modality LUT Sequence, 16-bit, first mapped 0, data `[0, 100, 200, 300]`, stored `[0, 1, 2, 3, 5]` decodes to `[0, 100, 200, 300, 300]`. First mapped 2, data `[10, 20, 30, 40]`, stored `[0, 2, 3, 5, 7]` decodes to `[10, 10, 20, 40, 40]` (PS3.3 C.11.1.1.1, below the first mapped value the first entry, above the last the last). Slope 2 and intercept 7 present beside the sequence are ignored (HLD 18.1 "it wins") | same, fixture citing C.11.1 and C.11.1.1.1 | The incumbent's `lut[e]` without subtracting the first mapped value, which gives `[10, 30, 40, ..]`. The slope applied after the table | implementation, Claude |
| AC6 | VOI LUT wire for an 8-bit item, first mapped -2, data `[0, 85, 170, 255]`: 16 + 16 bytes with those values. After `accept_voi_lut`, the tier C raster maps post-modality `-3, -2, -1, 0, 1, 2` to bytes `0, 0, 85, 170, 255, 255` (PS3.3 C.11.2.1.1) | `crates/ocelli-wasm/tests/remote_display.rs`, render-worker feature | First mapped read unsigned. Declared count 0 not read as 65,536 | implementation, Claude |
| AC7 | A 16-bit item, first mapped 0, data `[0, 1024, 2048, 4095]`, draws bytes by DICOM's declared output range (PS3.3 C.11.2.1.1, the operator's answer to Open question 1), `round(v * 255 / 65535)`: `0, 4, 8, 16` (`1024 * 255 / 65535 = 3.984`, `2048 * 255 / 65535 = 7.969`, `4095 * 255 / 65535 = 15.934`) | same | Today's clamp, `0, 255, 255, 255`. The incumbent's shift by `bitlength(4095) - 8 = 4`, `0, 64, 128, 255` | implementation, Claude |
| AC8 | Valid draw with a window, then `accept_voi_lut` with a stale epoch refused and the bitmap and readback unchanged, then a valid accept installs. A `SetWindow` batch is then refused whole with readback centre and width unchanged. `accept_voi_lut(enable 0)` restores the earlier window and the same batch applies | session test in `crates/ocelli-wasm/src/session.rs` | Replacing the LUT silently with the window, or applying the window under the LUT. Losing the earlier window | implementation, Claude |
| AC9 | A frame with both a pair and a VOI LUT item records `window_source` 5 and a null window | `remote_independent.rs` | The pair preferred, contrary to `window_of` | implementation, Claude |
| AC10 | Frame A with a LUT, then frame B without, through the packaged render worker with mocked glue: `accept_voi_lut(enable 0)` is called before B's publish | `packages/core/src/stack-render.worker.test.ts` | A's LUT drawing B | implementation, Claude |
| AC11 | `facts.generated.ts` equals what `facts_typegen.rs` writes, byte for byte, and `readFrameFacts` reads every offset from it | `cargo test -p ocelli-wasm --test facts_typegen`, `frame-facts.test.ts` | Offsets restated by hand | implementation, Claude |
| AC12 | `readFrameFacts` returns null for 75 and 77 bytes, kind 2, columns 0, a sample length that disagrees with `columns * rows * 4` monochrome or `* 12` RGB, a non-finite centre, code 4 before F-303, code 6, and reads AC3's record as `{ windowSource: "range", window: { source: "range", fn: "linear_exact" } }` | `packages/core/src/frame-facts.test.ts` | Throwing. Reading a colour frame's zero window as a window | implementation, Claude |
| AC13 | `stage_modality()` answers `PT` for a stored value `PT ` and an empty string when Modality is absent, and refuses `not-staged` with nothing staged | `remote_independent.rs` | A padded value, or a throw on absence | implementation, Claude |
| AC14 | The packed `@ocelli/core` tarball carries `dist/stack-decode.worker.js`, `dist/stack-render.worker.js`, `dist/frame-facts.js`, `dist/stack-workers.js` and their `.d.ts`. Neither worker imports `@ocelli/wasm` or a `/lib/` URL | `scripts/package_check.py` rows and a static import scan | A worker that only runs inside the folder viewer | implementation, `packages` gate, Claude |
| AC15 | Neither packaged worker builds a view over wasm memory | the existing ESLint rule over `packages/core/src` | `new Uint8Array(memory.buffer)` in a worker | implementation, Claude |
| AC16 | A decode worker trap poisons that worker only, the render worker keeps its last frame, and a respawned decode worker draws again | `stack-decode.worker.test.ts`, `stack-render.worker.test.ts` with mocked glue | One trap taking down both, or a poisoned worker calling an export | implementation, Claude |
| AC17 | `openStackDecodePool` with `decodeWorkers` 0, 5 and 1.5 and an unknown key throws before any worker starts, the default on a 2-core host is 2, and `defaultWindow` defaults to `"auto"` | `stack-workers.test.ts` | Passing 8 through to `openDecodePool`. A library default of `"range"` | implementation, Claude |
| AC18 | Real Chromium on this Linux host, development evidence only: the packaged workers draw a synthetic monochrome frame with an 8-bit VOI LUT, a synthetic RGB frame and AC3's range frame into an `OffscreenCanvas`, and each canvas digest equals the bytes AC1 and AC6 predict on the tier C raster | `packages/core/browser/stack.mjs`, new, the `cpu-canvas.mjs` pattern, wired into the `packages` arm by F-301 | A worker that passes mocks and fails on real glue | integrated browser, Linux development. The equipped Mac run is the sprint's |
| AC19 | Amended 2026-12-09, operator. The folder viewer's workers admit code 3 and code 5, draw a code 5 frame through its table (AC6's item drawn as bytes `0, 0, 85, 170, 255, 255`, PS3.3 C.11.2.1.1 and C.11.6), refuse the W/L tool, a preset and a window override on it with `voi-lut-active` while pan and zoom still move the camera, draw a Modality LUT frame, and the `viewer-browser` suites stay green | existing suites plus one remote case for each | The folder viewer drawing a code 5 frame without its LUT, or through the pair beside it | integration, Claude |
| AC20 | The decode module stays inside `ci/wasm-decode-size.json` and the render module inside `ci/wasm-size-budget.json`, measured with `bin/ocelli.sh wasm` release builds, and `DECODE_EXPORTS` grows by exactly `set_window_rules`, `stage_modality`, `voi_lut_ptr`, `voi_lut_len` and the render list by `accept_voi_lut`. If either module grows past its budget the implementer stops and reports to the lead, and no budget file is re-baselined | `scripts/pin_and_size_check.py` | An unmeasured size claim, an unnamed export, a budget raised to fit | integration, Claude |
| AC21 | Shared pool, D-36: one pool of 2 decode workers and two render workers connected by `connectStackRenderWorker`. A frame requested on render worker A's port is posted on A's port only, and B's port receives nothing. A third connection after `disconnect` of A reuses no port id | `stack-workers.test.ts` with mocked glue and real `MessageChannel`s | A broadcast to every port. A pool per view. A port id reused while a late frame can still arrive | implementation, Claude |
| AC22 | Aspect forwarding: a synthetic frame with Pixel Spacing `2\1` (PS3.3 10.7.1.3) reaches the render worker with its display aspect record, and the worker calls `apply_frame_commands_with_aspect` with that record. A square-pixel frame passes the record unchanged. F-301's AC10 draws it in the browser | `stack-render.worker.test.ts` with mocked glue | The record dropped, so square pixels are drawn. Aspect computed again in TypeScript | implementation, Claude |
| AC23 | Port scoping: one URL staged for ports A and B. `release` tagged A leaves the body staged and B's next frame decodes with no fetch. `release` tagged B then calls `release_body`, which answers 1. A newer `fetch` from A aborts A's older one, and a `fetch` from B while A's is in flight aborts nothing and runs after it. An untagged `release` drops the body whatever the set holds | `stack-decode.worker.test.ts` with mocked glue | A tagged release that drops another view's body. One view aborting another view's request | implementation, Claude |

## Approach

Slice A, `ocelli-pixel`: `range_window`, AC1 and AC2, fixtures first. Slice B, `ocelli-dicom`: move `optional_lut` into a shared private helper, add `frame_modality_lut` and `frame_voi_lut`, keep `open_frame`'s tests green. Slice C, decode route, after F-299's Rust half: the two refusals replaced, the LUT wire, code 3, `set_window_rules`, `stage_modality`, AC3 to AC5, AC9, AC13. Slice D, render: `Presentation::install_voi_lut` and `remove_voi_lut`, `accept_voi_lut`, the declared-range byte scaling in `colour.rs`, AC6 to AC8. Slice E, TypeScript: typegen, `frame-facts.ts`, both workers, `stack-workers.ts` with the shared pool, the render worker start and connect, aspect forwarding and port scoping, AC10 to AC12, AC14 to AC17, AC21 to AC23. Slice F, F-299's fetch handler inside `stack-decode.worker.ts`, F-299's AC8 to AC13. Slice G: browser rows and folder viewer admission, AC18 and AC19. Slice H: sizes, AC20.

Rejected: shipping the folder viewer's workers verbatim, whose intent and settle protocol no library caller needs. Applying the VOI LUT in the decode worker, which would hand the render worker display values, break stage order and make `SetWindow` silently wrong. A second LUT formula in `ocelli-wasm`. A main-thread decode (D3). One render worker hosting several sessions, a session-singleton rewrite outside S52 (D-36). A pool per view, which multiplies decode instances by the view count. Splitting slice D into a follow-up story, declined by the operator's answer to Open question 5. Normalising the VOI LUT bytes inside `ocelli-pixel`'s `LutChain`, which the GPU path and the local route also read, so the change would move every consumer instead of the one byte sink.

## Dependencies, write ownership and resources

Declared: none. Source-level: slice C edits `remote.rs` after F-299's Rust half lands, because F-299 factors `stage_body`'s post-parse tail into `stage_parsed`, which slice C then edits. F-301 and F-303 depend on this story. Slice F depends on F-299's `stage_part10` export. Slice D's `session.rs` edit follows F-302 slice A.

Shared files across the sprint, and the safe order. This table is the lead's order and every sibling plan uses it:

| File | Writers, in order |
|------|------------------|
| `crates/ocelli-wasm/src/remote.rs` | F-299 (stage_part10, staged_identity, stage_parsed), then F-300 slice C, then F-303 |
| `crates/ocelli-dicom/src/lib.rs` | F-299 (`instance_identity` re-export), then F-300 slice B |
| `crates/ocelli-wasm/tests/remote_independent.rs` | F-299, then F-300, then F-303 |
| `crates/ocelli-wasm/tests/remote_display.rs` | F-300, then F-303 |
| `crates/ocelli-pixel/src/lib.rs` | F-300 slice A, then F-303 |
| `packages/core/src/stack-decode.worker.ts` | F-300 slice E, then slice F (F-299's handler), then F-303 |
| `packages/core/src/stack-workers.ts`, `options.ts`, `index.ts`, `frame-facts.ts` | F-300 first, with F-299's types landing in slice F. After that F-301, F-302 slice B (`releaseBodies` on the pool) and F-303 edit them one story at a time, three-way merge |
| `scripts/pin_and_size_check.py` | F-299, then F-300, then the others (F-301, F-302, F-303) |
| `ci/wasm-decode-size.json`, `ci/wasm-size-budget.json` | never re-baselined in S52. A module past its budget stops the implementer, who reports |
| `crates/ocelli-wasm/src/session.rs` | F-302 slice A, then F-300 slice D, then F-301 |
| `packages/core/src/stack-render.worker.ts` | F-300 creates and owns it first, then F-301, then F-302 slice B and F-305 |
| `packages/core/browser/stack.mjs` | F-300 creates and owns it first, then F-301, then F-302 slice B and F-305, then F-303's row |
| `scripts/package_check.py` | F-298 and this story, one function each, three-way merge |

Written by this story alone in S52: `crates/ocelli-pixel/src/range_window.rs`, `crates/ocelli-pixel/tests/range_window.rs`, `crates/ocelli-dicom/src/frame_presentation.rs`, `crates/ocelli-dicom/src/frame_open.rs`, `crates/ocelli-viewport/src/presentation.rs`, `crates/ocelli-render/src/colour.rs`, `crates/ocelli-wasm/tests/facts_typegen.rs`, `packages/core/src/facts.generated.ts`, `examples/folder-viewer/src/decode-worker.js`, `render-worker.js`. Every other file this story writes is in the table above. Browser runs are exclusive on the host.

## Verification and evidence reuse

Focused, on this Linux host: `bin/ocelli.sh check ocelli-pixel`, `check ocelli-dicom`, `check ocelli-viewport`, `check ocelli-render`, `check ocelli-wasm`, `bin/ocelli.sh test ocelli-wasm --features render-worker --test remote_display`, `npx vitest run packages/core/src/stack-*.test.ts packages/core/src/frame-facts.test.ts`, `bin/ocelli.sh wasm` (release, both modules), `node packages/core/browser/stack.mjs`, `bin/ocelli.sh gate --floor`, `gate corpus`, `gate viewer-browser` without equipped mode. Mutations, each red then restored: range over stored extremes (AC2), LINEAR for the range window (AC1), Modality LUT without the first-mapped subtraction (AC5), the old clamp in `preset_index` (AC7), dropping `enable 0` before a non-LUT frame (AC10), posting a frame on every port (AC21), dropping the aspect record (AC22), releasing on a tagged release with another port still recorded (AC23). Equipped sprint verification is on the operator's Mac later and is not claimed by a Linux run. A rebuilt module invalidates AC20's measurement. Final: the feature profile at integration, the sprint profile once at sprint end.

Development verification runs on Linux. In `gate corpus` the seven lossy decode-digest rows `syntax/j2k_lossy.dcm`, `j2k_lossy_empty_bot.dcm`, `htj2k_lossy.dcm`, `htj2k_lossy_empty_bot.dcm`, `jpegxl_lossy.dcm`, `jpegxl_lossy_empty_bot.dcm` and `jpegxl_xyb_rgb8.dcm` are named in this story's evidence as a known Linux environment difference and never recorded as a Linux pass. Any other corpus failure blocks.

## Boundary and tier

- wasm-bindgen: `ocelli-wasm` only
- Pixels across the boundary: no. Samples go decode worker to render worker by transfer, as F-202. The VOI LUT is a table, not image pixels, and takes the same hop. The main thread receives `FrameFacts`, extents, flags and a window.
- Render-loop allocation: none. The LUT wire is reserved at the first decode that carries an item. `install_voi_lut` builds one `LutDescriptor` per accepted frame that carries one, outside the draw.
- unsafe: none
- Tier A (WebGPU): degraded, the packaged render worker draws through the CPU raster on every tier, operator Option A, and never calls `resolvedTier`. The GPU LUT chain is not wired to a committed stack frame and is not claimed. A VOI LUT chain has no section 18.4 uniform, `VoiParams::from_chain` already reports it unavailable, so no GPU route could silently differ.
- Tier B (WebGL2): degraded, the same CPU raster, the same statement.
- Tier C (CPU): full. The raster maps through `LutChain`, so the LUT reuses `ocelli-pixel` once, D-07.

## Tests

| Category | What it proves | Where |
|----------|----------------|-------|
| fixture | AC1, AC2, PS3.3 C.11.1 and C.11.2.1.3.2 | `crates/ocelli-pixel/tests/range_window.rs` |
| fixture | AC5, PS3.3 C.11.1 and C.11.1.1.1 | `crates/ocelli-wasm/tests/remote_independent.rs` |
| fixture | AC6, AC7, PS3.3 C.11.2.1.1 | `crates/ocelli-wasm/tests/remote_display.rs` |
| unit | AC3, AC4, AC8, AC9, AC13 | the same files and `session.rs` |
| unit | AC10 to AC12, AC15 to AC17, AC21 to AC23 | `packages/core/src/*.test.ts`, `facts_typegen.rs` |
| browser | AC18 | `packages/core/browser/stack.mjs` |
| regression | AC19 | `viewer-browser` suites |
| size | AC14, AC20 | `packages` gate, `bin/ocelli.sh wasm` |

## Parity surface covered

Appendix B's "Viewport types" STACK row gains the Modality and VOI LUT Sequence display on the browser route, which cornerstone3D 5.8.2 displays. The oracle has rows for the local route only, so this is fixture evidence, not oracle evidence. "VOI LUT functions" is unchanged. The migration target's own parity is legacy cornerstone-core 2.6.1, judged in S53's trial port.

## Deviations

D-36: one render worker per view with a shared decode pool, against HLD sections 9 and 24's one render worker owning every OffscreenCanvas. Written to `docs/hld/DEVIATIONS.md` with this plan's approval, and cited by F-301. None in this story's own arithmetic.

## LLD impact

`docs/lld/public-api.md` (FrameFacts, the worker protocol with its per-view ports and port scoping, `StackWorkerOptions`, `openStackDecodePool`, `StackDecodePool`, D-36), `docs/lld/pixel-pipeline.md` (`range_window`, record codes 3 and 5, VOI LUT byte scaling), `docs/lld/viewport.md` (`install_voi_lut`, `remove_voi_lut`), `docs/lld/frame-open.md` (the two shared LUT resolvers, the remote route no longer refusing), `docs/lld/typescript-packaging.md` (two workers in the tarball), `docs/lld/feature-availability.md` (the remote route's LUT rows).

## User-facing documentation impact

`README.md` package section: the two workers and the two module URLs a host serves same-origin. `examples/folder-viewer/src/use.html`: Modality LUT frames now display on the remote route, and (amended 2026-12-09, operator) a monochrome VOI LUT frame draws through its table with window controls refused as `voi-lut-active` while it governs. `more.html`: the remote `modality-lut` refusal row becomes available, and (amended 2026-12-09, operator) a VOI LUT frame draws through its table on the folder viewer's DICOMweb route and through the package, while the local preview still does not apply one.

## Open questions

Answered and reused, not re-asked: VOI arithmetic follows DICOM, no LINEAR_EXACT option (operator, 2026-12-03, decision 1). Colour shown as stored (operator, 2026-12-03, decision 4). Routine decisions 9 (fetch handler as a slice here), 14 (XA and XRF Modality LUT policy recorded by the implementer), 15 (folder viewer keeps its workers), 16 (decode count `min(hardwareConcurrency, 4)`), 25 (`set_window_rules` ships its five-parameter shape once) take their recommendation (operator, 2026-12-03, decision 5).

Every question below was answered by the operator, 2026-12-08, S52 design round, "Accept all recommendations".

1. **VOI LUT Sequence output to display bytes.** Answer: option (a), DICOM's declared output range, `byte = round(v * 255 / (2^bits - 1))`, PS3.3 C.11.2.1.1, not the incumbent's shift by the largest entry's bit length. What it changed: item 6 and scope item 4 name the rule, AC7 fixes one expected row and rejects the incumbent's, slice D writes it once in `colour.rs`, and F-306 states the difference.
2. **Two views, two render workers.** Answer: option (a), one render worker per view with a shared decode pool, recorded as D-36 against HLD sections 9 and 24. What it changed: `openStackWorkers` became `openStackDecodePool`, returning a `StackDecodePool` every view shares, with the internal `startStackRenderWorker` and `connectStackRenderWorker` F-301 calls per view. F-301's assumptions A2, A4 and A5 are scope items 10 to 12 here and AC21 to AC23, and F-301 cites them. The Deviations section cites D-36.
3. **Default window for a pair-less frame.** Answer: option (a), the library default stays `"auto"` and the port sets `defaultWindow: "range"`. What it changed: item 8, the `StackWorkerOptions` comment, AC17's default check, and F-306's guide text.
4. **Windowing a frame that carries a VOI LUT.** Answer: option (a), a window command is refused by name while stage 2 is the file's LUT, and a call drops the file's LUT. What it changed: item 9 keeps `Presentation::set_window`'s refusal, AC8 tests it, and F-301 surfaces `voi-lut-active` and its `useFileVoiLut(false)` call, which reaches `accept_voi_lut(enable 0)`.
5. **Scope against the 2w estimate.** Answer: option (a), the story stays whole. What it changed: slice D stays in, the estimate is 12.5 to 15.5 days with the design round's additions, and the split is listed among the rejected alternatives.

6. **Who binds a VOI LUT to its frame.** Lead decision after slices C and D review pass 1, S3, 2026-12-09: the session, not the worker. A table belongs to its frame. The session keeps an accepted table on the frame's cache entry beside the F-247 mask, reinstalls it on a resident show, and drops any installed table at every commit and every show of a frame without one. `accept_voi_lut(enable 0)` keeps its identity check. A snapshot binds its LUT to the frame it was captured on, review pass 2, D1, and a drop that would leave a LUT installed refuses. What it changed: the state rows above, and AC10's worker-sent `enable 0` is no longer what keeps A's table off B.

Implementation and review: every slice is implemented by a Claude agent and every change is reviewed by a separate Claude agent who is not its author, no GLM (operator, 2026-12-08, S52 design round).

## Amendment, 2026-12-09, operator

The operator adopted the folder viewer's VOI LUT drawing into S52 as an amendment to F-300. The folder viewer's DICOMweb route now draws a monochrome window source 5 frame through its VOI LUT item's table instead of refusing it as `voi-lut`. The decode worker carries the item's wire on the frame message as `voiLut`, and the render worker installs it with `accept_voi_lut(enable 1)` after the frame commit, as the package's stack render worker does. A code 5 record without a wire, a wire beside any other record, a glue without `accept_voi_lut` or a table the session refuses still refuses the frame as `voi-lut`, so the frame is never drawn through the window pair beside its table. While the table governs, the page refuses the W/L tool, a window drag, a window preset and a window override with `voi-lut-active` and sends no SetWindow, and pan, zoom, rotate, flip and invert still apply. Item 9 of the scope, decision 9, the folder viewer row of the consumer and provider map, AC19 and the user-facing documentation sentence are amended to agree, each marked as amended. Status stays approved.
