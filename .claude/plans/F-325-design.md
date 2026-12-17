# F-325, Promote the F-322 CPU experiments: renderer CPU per image in dual-stack cine with identical output bytes

**Status**: approved
**Epic ref**: E17.19
**Sprint**: S53.1
**Estimate**: 2w

Approved by the operator's decision of 2026-12-16 to land the F-322 CPU work in S53.1.

This plan is a promotion of reviewed experiment commits. It adds no new arithmetic.
Its whole claim is that a measured CPU reduction arrives with the drawn bytes
unchanged, so every area below is argued from an identity key, an exhaustive
check, or a byte comparison against a fresh producer.

## Normative source, transcribed

### `docs/hld/23-performance-rules.md` section 26, performance rules

```text
- No allocation in the render loop.

- One queue.submit() per frame.

- Prefer a uniform update to a texture update. Window/level is thirty-two bytes, not a re-upload.

- Batch pointer events into one command buffer per animation frame. Never cross the boundary per event.

- Measure with the benchmark harness before optimising anything. The intuitions that work in JavaScript do not transfer.
```

The last bullet is a dependency, not advice. Every number this plan cites was
measured before the change that carries it, and this plan measures nothing.

### `docs/hld/17-cache-and-allocation.md` section 20, cache and allocation discipline

```rust
pub trait Budgeted { fn bytes(&self) -> usize; }
pub struct Lru<K, V: Budgeted> {
    budget: usize,
    used: usize,
    /* ... */
}
impl<K, V: Budgeted> Lru<K, V> {
    /// Returns the entries evicted to make room, so the caller can emit events.
    pub fn insert(&mut self, k: K, v: V) -> Vec<(K, V)> { /* ... */ }
}
```

```text
- **No allocation in the render loop.** Pre-size everything at viewport creation. A frame that allocates is a frame that can stutter.

- **Decode into caller-provided buffers** — fn decode(&self, src: &\[u8\], out: &mut \[u8\]), never a Vec returned per frame.

- **Use bytemuck::cast_slice** for reinterpreting pixel buffers. Hand-written transmutes are unsafe code with no upside here.

- **Reuse staging buffers by size class.** Texture uploads should draw from a small pool, not allocate.
```

`bytemuck::cast_slice` is the route the promoted `Stored::as_le_bytes`
(`crates/ocelli-core/src/value.rs:26-30`) takes, and it is why that change adds
no `unsafe`.

### `docs/hld/21-worker-protocol.md` section 24, worker protocol

```text
main -> decode : { kind:'decode', seriesId, frameIndex, buffer } [transfer]
decode -> render : { kind:'frame', frameId, buffer, meta } [transfer]
main -> render : { kind:'commands', buffer } [transfer]
render -> main : drained event ring [copy]
// Always transfer, never copy:
// worker.postMessage(msg, [msg.buffer]);
```

```text
Three roles: the main thread, N decode workers each with its own WebAssembly instance, and one render worker owning the GPUDevice and every OffscreenCanvas. Decode workers never touch the GPU; the render worker never decodes.
```

Line 24 of that file is exactly:

```text
render -> main : drained event ring [copy]
```

The promoted frame wire gains a `sampleFormat` field, which this block does not
name. That is a wire-shape decision the HLD does not make, recorded under What
the specification does not cover. The optional onepost area would change line
24 itself, and is treated separately.

### `docs/hld/14-the-boundary-in-code.md`, the event ring

```rust
#[repr(C)]
pub struct Event {
    pub kind: u32,
    pub viewport: u32,
    pub seq: u64,
    pub payload: [u8; 32],
}
// 48-byte stride. JS reads with a DataView at header_size + i * 48.
```

```text
*Fixed stride so the JavaScript side is arithmetic, not deserialisation. Drain once per animation frame; surface `dropped` in telemetry rather than swallowing it.*
```

The drain-once-per-animation-frame rule is what onepost must preserve, and what
the promoted tree already satisfies.

### `docs/hld/15-lut-chain.md` section 18.2, the three VOI functions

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
// PS3.3 C.11.2.1.3.1 -- SIGMOID. Requires w > 0.
// y = (ymax - ymin) / (1 + exp(-4 * (x - c) / w)) + ymin
```

The comparison is `<=` at the lower bound in both LINEAR and LINEAR_EXACT, and
`<` never appears. The LINEAR clamp at `c' - w'/2` and the LINEAR_EXACT clamp
at `c - w/2` are what the `x <=` line means.

### `docs/hld/15-lut-chain.md` section 18.3, the fixture table

```text
| **Input (HU)** | **LINEAR** | **LINEAR_EXACT** | **Why this row** |
|----|----|----|----|
| −160 | 0.000 | 1.594 | LINEAR boundary is c'−w'/2 = −160 exactly; the comparison is \<=, so this clamps |
| 40 | 127.819 | 127.500 | The window centre. A 0.32 divergence no reviewer would see by eye |
| 240 | 255.000 | 255.000 | LINEAR upper bound is c'+w'/2 = 239, so 240 clamps |
| −60 | 63.910 | 63.750 | Mid-lower quarter; catches sign and slope errors |
```

D-13 records that the `-160` LINEAR_EXACT cell is wrong and that the formula
wins. This plan changes no formula, so it inherits the existing fixtures and
D-13 unchanged.

### `docs/hld/13-core-types.md` section 16, coordinate spaces

```rust
/// CSS pixels inside a viewport element. Origin top-left, y increases down.
pub enum Canvas {}
/// DICOM patient coordinate system (LPS), millimetres.
pub enum World {}
/// Voxel indices within a volume. Origin at voxel (0,0,0).
pub enum Index {}
#[derive(Debug, PartialEq)]
pub struct Pt<S> { pub x: f64, pub y: f64, pub z: f64, _s: PhantomData<S> }
// NOTE: derive(Clone, Copy) would add an S: Clone bound that the marker
// types do not satisfy. Implement by hand.
impl<S> Clone for Pt<S> { fn clone(&self) -> Self { *self } }
impl<S> Copy for Pt<S> {}
impl<S> Pt<S> {
    pub const fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z, _s: PhantomData }
    }
}
pub struct Transform<A, B> { m: glam::DMat4, _p: PhantomData<(A, B)> }
impl<A, B> Transform<A, B> {
    pub fn apply(&self, p: Pt<A>) -> Pt<B> { /* ... */ }
    pub fn inverse(&self) -> Transform<B, A> { /* ... */ }
    pub fn then<C>(&self, next: &Transform<B, C>) -> Transform<A, C> { /* ... */ }
}
```

This story caches the output of the existing inverse. It adds no coordinate
type, no new space and no new conversion. `Pt<Canvas>` and `Pt<World>` stay
non-interchangeable.

### `docs/hld/11-decision-log.md` D3, D4, D5 and D14

```text
| D3 | Pixels never cross the boundary | Decode in wasm, render in JS | The main architectural gain |
| D4 | Events polled from a ring, per frame | A JS callback per event | Removes the hot-path crossing; free coalescing |
| D5 | Single-threaded, one instance per worker | wasm-bindgen-rayon from the start | Stays on stable Rust |
| D14 | Attestation claims measured divergence | Claim bit-exact reproducibility | Honest, publishable, and actually achievable |
```

D14 is the reason the acceptance rows separate two claims. The bit-identity
claim is Ocelli's own output across this change. It is not a bit-exactness
claim against cornerstone3D, which remains a measured divergence.

### `docs/hld/24-agent-code-standards.md` section 27.2 and 27.3

```text
| R3 | Every function doing pixel arithmetic needs a fixture test with hand-computed values, citing the DICOM section | This is the defect class that reaches patients |
| R5 | No unsafe outside the allow-list (ocelli-wasm/src/ring.rs, ocelli-core/src/cast.rs) | Keeps the audit surface to two files |
| R6 | Provenance trailer on every commit | Cheap now; a retrofit across sixty thousand lines is not, and a device pathway may require it |
```

```text
- That a new test would actually fail if the code were wrong. Mutate one constant, re-run, confirm it goes red.
```

R3 is why every area below names a fixture or exhaustive test. The mutation
rule is why the mutation proofs are reported per area, including where none was
recorded.

### `docs/hld/DEVIATIONS.md` D-07, the third tier

```text
| D-07 | §7, "Two capability tiers, one codebase", both of them GPU | A third tier, **C, CPU**. The resolved tier may be `Cpu`, and every tier-gated feature declares its CPU answer | ... |
```

### `docs/hld/DEVIATIONS.md` D-36, the worker-per-view packaged route

```text
| D-36 | §9, "**Start single-threaded per worker.** N decode workers, each holding its own WebAssembly instance; one render worker owning the GPUDevice and every OffscreenCanvas; the main thread doing DOM, events and tool UI." §24, "Three roles: the main thread, N decode workers each with its own WebAssembly instance, and one render worker owning the GPUDevice and every OffscreenCanvas. Decode workers never touch the GPU; the render worker never decodes." | The packaged stack route runs one render worker per view, each owning that view's one OffscreenCanvas, and one decode pool that every view shares. ... Decode workers still never touch the GPU and render workers still never decode | ... |
```

D-36 is why every tier of the packaged stack view runs the tier C CPU raster,
so this CPU change is the change every tier receives.

### `docs/lld/cache.md:529-534`, the committed frame

```text
`CommittedFrame` is columns, rows and the `Stored` samples, and nothing
else. The session receives no `StoredPixelDescription` and no `ImagePlane`,
and building a `DecodedFrame` would mean fabricating a geometry. Its
`bytes` is the sample count times `size_of::<Stored>()`, 4, saturating at
`usize::MAX`, so a 512 by 512 monochrome frame is 1,048,576 bytes. That is
why this crate depends on `ocelli-core`, which `ocelli-pixel` already did.
```

This LLD text is already false for F-247 and F-300, and the promoted tree makes
it false again in a new way: the frame now holds a `CompactSamples` handle.

### `docs/lld/cache.md:548-558`, residency and the displayed frame

```text
**Residency is a query that is not a use.** `is_resident` reads through
`Lru::peek`, which moves no tick, and removes nothing on a mismatch.
`show_resident` is the use. It refuses any index but the viewport's
selected one with the `Selection` refusal and draws nothing, a hit copies
the samples into the displayed frame's two buffers and adopts it with
generation 0, a mismatch is F-224's stale removal and leaves the display as
it was, and a miss changes nothing. **The displayed frame is outside the
budget.**
```

The promoted resident show does not copy the samples. It adopts the cache
entry's shared handle. That sentence needs correcting.

### `docs/lld/render-graph.md:708-715`, the settled nearest draw

```text
Settled nearest draws of unmasked, axis-aligned monochrome frames use
the same inverse at device centres. When both off-diagonal terms are
zero, a row index depends only on y and a column index only on x. The
raster maps up to 1024 columns at a time, reuses identical rows and
checks every column before copying a uniform run pattern. Exact unsigned
12-bit samples can reuse a preset result from this draw in a 16 KiB
table. A change of frame or presentation never reuses that table.
Other samples go through the same preset mapping directly.
```

The promoted tree replaces the 16 KiB per-draw table with a per-raster
98,304-entry table that survives a draw, and caches the geometry beside it.
This paragraph is the one the render-graph LLD correction replaces.

### `docs/lld/pixel-pipeline.md:279-291`, the automatic window

```text
- `auto_window` is a pool of one over unpacked samples. The per-image window
  the folder viewer computes is the frame route, `auto_window_frame`, F-277:
  the same pool of one, reserved once at 2^20 values, whose stride
  `count.div_ceil(2^20)` reads the stored samples straight from the decoded
  bytes, PS3.3 C.7.6.3, so nothing proportional to the frame is ever
  materialised for the window. At or under the cap the stride is one and
  every sample is read, and above it the frame route and `auto_window` read
  the samples at indices 0, stride, 2 x stride, so the window's values are
  `auto_window`'s bit for bit on every frame size. A source that is not the
  one described frame refuses with `AutoWindowError::FrameRead`.
```

`auto_window` now returns the histogram route's answer when it can, and that
route must be the pool's answer bit for bit. This text needs the histogram
sentence.

### `docs/lld/pixel-pipeline.md:354-390`, the PET percentile window

```text
`ocelli_pixel::positive_percentile_window` is the migration target's own PET
rule, ... The
kept values go into a caller scratch sized by `percentile_scratch_len`, which
is never grown, and a short scratch refuses with `Scratch`.
```

The promoted decode route ranks the already-unpacked stage one samples through
`positive_percentile_window_samples` rather than re-reading the frame bytes.
This text needs the samples route beside the frame route.

### `docs/lld/public-api.md:1018-1020`, the drain

```text
The render worker drains the
event ring once per animation frame and posts the copy as one `events`
message, D4, and the view dispatches each named event on the host.
```

This is the sentence onepost would change. It is not changed by the base
promotion.

### `docs/lld/public-api.md:805-807`, the stack view's route

```text
Every frame draws on the CPU raster, so `route` is `"cpu"` and `drawing`
is `"available"` on every tier, and no GPU claim is made.
```

This is the tier statement the packaged stack view already makes, and the
reason the three tier rows below are not three different code paths.

## What the specification does not cover

This section is not empty. Each item is a decision this plan makes that no HLD
or LLD sentence makes for it.

- **How a CPU raster may memoise the LUT chain.** Section 26 says to measure
  first. Section 20 gives `Budgeted` and `Lru` but nothing about a raster-local
  memo. The table key, its generation, its 768 KiB size and its lifetime are
  this plan's. The key is `Presentation::table_identity`
  (`crates/ocelli-viewport/src/presentation.rs:320`) and the plan states below
  why equality is enough.
- **How a CPU raster may memoise the inverse's geometry.** No HLD sentence
  names a geometry cache. `View::cache_key`
  (`crates/ocelli-viewport/src/view.rs:214-230`) names the 14 view fields the
  inverse reads, and `GeometryKey` (`crates/ocelli-render/src/cpu.rs:133-147`)
  adds source, target, device extent and DPR. That set is this plan's.
- **Whether a transient JS wrapper counts as render-loop allocation.**
  Section 26 forbids allocation in the render loop and section 20 says to
  pre-size everything at viewport creation. Neither says whether one
  `Uint8ClampedArray` view and one `ImageData` wrapper per presented frame, over
  a pre-sized pixel buffer, is the allocation the rule forbids. The operator
  approved the fresh-view design on 2026-12-15, and this plan records the
  wrapper as deviation D-40: it allocates a JS wrapper object, never pixel
  storage.
- **The u16 frame wire.** Section 24's block has no `sampleFormat` and no u16
  form. The promoted decode worker may send half the bytes with a named format.
  The field name, its two values and its refusal rules are this plan's.
- **The preset table's key range.** No HLD sentence gives a key range or a
  table size. The plan states the range `[-32768, 65536)` and the 98,304
  entries because `compact_word` admits exactly `0..=65535` and signed CT
  samples reach `-32768`.
- **The resident show's ownership.** Section 20 gives a budget and eviction.
  No sentence says a displayed frame may hold a cache entry's samples by
  reference count after the entry is displaced. The plan makes the handle the
  authority, which is the only way a resident show can copy no sample and still
  draw the frame it was shown.
- **A CPU-cost threshold.** The HLD states no CPU cost bound. The S53.1
  allocation supplies the workload and the thresholds F-322 accepted: median
  fps at least 29.5 and median p95 at most 33.4 ms per view. This plan reuses
  them and adds no new threshold.
- **LLD staleness.** `docs/lld/cache.md:529-534` says `CommittedFrame` is
  samples and nothing else, false since F-247 and F-300. `cache.md:540` says
  only `commit_cached_frame` fills the cache, false since F-301.
  `render-graph.md:708-715` describes the per-draw 16 KiB table. None of these
  is normative, but each is a place a reviewer will read and be misled.

## Problem and reproducer

The measured gap, recorded on an idle host in the F-322 progress note at
`/data/projects/ocelli/.claude/scratch/F-322-progress.md:426-430` (quoted with
`sed -n '426,430p'`, recorded, not re-measured here):

```text
- Matched batch on an idle host ... N/result-cpu05 is exp/f322-all 2a62a5ef ...
- Playback CPU ms per image, cine1 dpr 1, CT/CT: f322-all 31.1, startup 32.0, legacy 20.2. CT/PT 30.1, 30.8, 20.1. dpr 2 CT/CT 34.2, 36.4, 19.6.
- Latency and memory improved clearly: CT/CT dpr 1 resident p95 12.3 vs startup 17.1 vs legacy about 16 to 18 ...
- Per process (cine1 CT/CT): renderer 23.0 vs startup 24.5 vs legacy 13.2. GPU about 5.8 both, browser 1.8 vs 1.3.
```

The whole remaining gap is the renderer process, not the GPU process and not
the browser process. That is the tier C CPU raster, its decode handoff and its
present path.

The reproducer, on the equipped host, is the matched trial batch:

```bash
node tools/bench/src/stack_trial.mjs --app ../dicom-tools-s53-trial --out <ignored-dir> \
  --candidate <built app_dist> --baseline target/f322/before --matched
```

`--matched` fixes DPR 1 (`tools/bench/src/stack_trial.mjs:492`), and a second
run without `--matched` fixes DPR 2. The 2026-12-16 matched batch records the
row this plan needs, the CPU ms per image, p95 and fps for CT/CT and CT/PT at
both DPRs, in the F-322 progress note section "2026-12-16 13:46": startup
32.72 to final-a 27.77 at DPR 1 CT/CT, 32.16 to 27.21 at DPR 1 CT/PT, 36.64 to
34.14 at DPR 2 CT/CT and 35.46 to 33.26 at DPR 2 CT/PT, every run at 30 fps
with zero skipped.

Current behavior on `exp/f322-final-a` is the experiment tree. Expected
behavior after promotion is the same drawn bytes with a lower renderer CPU per
image. The source identity that makes this a story is
`git diff d84e93ab exp/f322-final-a`, which is 48 files, 12,360 insertions and
787 deletions (`git diff --stat d84e93ab exp/f322-final-a`). The tree was never
gated, so the story exists to turn reviewed experiments into a verified
change.

## Scope, API and compatibility

In scope:

- Every non-merge commit in `d84e93ab..exp/f322-final-a`, listed in Approach,
  ported onto the base that already holds F-323's relabel guard and F-324's
  re-cache carry.
- The new wasm exports `commit_cached_frame_u16` and `cache_frame_u16`
  (`crates/ocelli-wasm/src/session.rs:3092` and `:3177`), and
  `sample_u16_ptr` and `sample_bytes_u16`
  (`crates/ocelli-wasm/src/remote.rs:3239` and `:3247`).
- The TypeScript type `SampleFormat = "f32" | "u16"`
  (`packages/core/src/bulk.ts:53`), exported from `@ocelli/core`
  (`packages/core/src/index.ts:45`), the optional `commitAllocatedU16` sink
  method, and the optional `commit_cached_frame_u16` member of the wasm exports
  it calls (`packages/core/src/bulk.ts:162`).
- The `sampleFormat` field on the render worker's port frame message, which
  the render worker requires (`packages/core/src/stack-render.worker.ts:39-41`).

Non-goals:

- No change to any tolerance, reference image, threshold or existing assertion.
  The one assertion change is the operator-approved replacement of the
  one-`ImageData`-at-bind count in `packages/core/cpu-canvas.mjs`, which the
  fresh-view design makes necessary and which the operator approved on
  2026-12-15 (`/data/projects/ocelli/.claude/scratch/F-322-progress.md:435`).
- No change to the LUT formulas, the interpolation geometry, the window
  selection rules or the sampling rule.
- No GPU stack drawing. The packaged stack view stays on the CPU raster under
  D-36.
- No onepost unless the matched batch says so. See Optional area.
- No wasm size re-baseline. The size records stay at their measured values
  unless a build exceeds the ceiling, which is a refusal, not an approval.

Compatibility:

- `SampleFormat` is a new exported type. It is additive.
- `commit_cached_frame_u16` and `cache_frame_u16` are additive wasm exports. A
  sink without `commit_cached_frame_u16` refuses a u16 wire with
  `ExportUnavailable` rather than reading it as f32
  (`packages/core/src/bulk.ts:501`, `:675`).
- The frame message's `sampleFormat` is required by the render worker, which
  refuses a frame without it with `attribute`. `bulk.ts` alone defaults an
  absent handoff form to `"f32"`. The stock pool's decode and render
  workers ship in the same `@ocelli/core` build, so they always agree. A
  caller that passes its own `decodeWorker` factory to `openStackDecodePool`
  must supply a decode worker from the same build, because the render worker
  refuses a frame from an older one.
- `show_resident`, `cache_frame`, `commit_cached_frame`, `is_resident` and
  `Displaced` keep their answers. The u16 arms answer as their f32 arms do,
  including a refused insert that admits nothing
  (`crates/ocelli-cache/src/lru.rs:181-184`).

Public signatures this story adds, exactly as they exist on the branch:

```rust
impl CommittedFrame<CompactSamples> {
    /// The words are already the compact form, and the handle is the caller's.
    pub fn new_u16(columns: u32, rows: u32, words: Rc<Vec<u16>>) -> Self;
}
pub enum CompactSamples {
    Full(Rc<Vec<Stored>>),
    U16(Rc<Vec<u16>>),
}
pub enum MonoSource<'a> {
    Stored(&'a [Stored]),
    Compact(&'a [u16]),
}
```

```ts
export type SampleFormat = "f32" | "u16";
interface SessionBulkExports {
  commit_cached_frame_u16?(ticket: number, len: number, viewport: number,
    columns: number, rows: number, index: number, epoch: number, content: bigint): number;
}
```

## Consumer and provider map

| Consumer / entry point | Concrete provider | Caller context / policy | Observable output |
|------------------------|-------------------|-------------------------|-------------------|
| Packaged stack view `show` (`packages/core/src/stack-view.ts`) | `stack-render.worker.ts` then `Session::show_resident` (`crates/ocelli-wasm/src/session.rs:1355`) | One pending show per view, epoch and content gated | The drawn RGBA of the shown frame, unchanged |
| Render worker draw (`packages/core/src/stack-render.worker.ts:773`) | `Session::draw_committed_target` (`session.rs:2495`) then `CpuRaster::raster_mono_into` (`crates/ocelli-render/src/cpu.rs:1308`) | `MonoSource::Compact` when the displayed handle is u16, `Stored` otherwise | The same bytes as a `Stored` draw of the same frame |
| Render worker present | `canvas.rs::blit_presented` (`crates/ocelli-wasm/src/canvas.rs:3007`) | One transient `ImageData` per presented frame | The presented canvas bytes |
| Decode worker (`packages/core/src/stack-decode.worker.ts:443-471`) | `StagedDecode::decode_staged` (`crates/ocelli-wasm/src/remote.rs:1441`) | Sends u16 only when every sample is exact and the reserved wire is half the f32 length | `sampleFormat` on the frame message and half the bytes, or the f32 wire |
| Render worker cache accept (`stack-render.worker.ts:857`) | `Session::cache_frame_u16` (`session.rs:3177`) | Prefetch of a u16 frame | The compact entry, no f32 plane |
| React `OcelliStackView` (`packages/react/src/OcelliStackView.tsx`) | `stackKeys` `WeakMap` and `displayKeys` `WeakMap` | Same array object and same field values reuse the last key | The same `setStack` and `setDisplay` calls |
| Folder viewer (`examples/folder-viewer/src/render-worker.js`) | `commit_cached_frame` and `show_resident` | Never prefetches | The same drawn bytes through the same raster |
| Trial runner (`tools/bench/src/stack_trial.mjs`) | The packaged app and the legacy page | Matched DPR 1 or DPR 2 | CPU ms per image, p95, fps and process snapshots |
| `stack.mjs --memory` | `frame_cache_pressure` and the render worker's `memoryBytes` | Budget 131072, 64 by 64 frames of 16384 bytes | Pressure counts and linear memory at shows 100 and 200 |

The unchanged consumers are the folder viewer, the video worker and every
`ocelli-render` caller outside the wasm session. They pass `MonoSource::Stored`
and read the same raster.

Units, rounding and selection: this story adds no unit and no rounding. The
selection it adds is `MonoSource::Compact` against `Stored`, and the conversion
`f32::from(word)` is the exact value `CommittedFrame::restore_into` writes for
the same word (`crates/ocelli-render/src/cpu.rs:205-243`). The selection of
the histogram route against the pool is in `ocelli-pixel` and is bit-identical
or it falls back to the pool.

## State transitions and invariants

| Entry point / starting state | Input or event | Resulting state and output | Refusal and preserved state |
|------------------------------|----------------|----------------------------|-----------------------------|
| Settled frame, cache hit | `show_resident(index, epoch, content, columns, rows)` | `displayed` takes the entry's `samples_shared()` handle, `stored_samples` moves to `spare_plane`, generation 0 | A miss changes nothing. A stale content is F-224's removal and the display is unchanged |
| Settled frame, u16 entry | A settled mono draw | `MonoSource::Compact` reads one word per pixel and writes the same bytes a restored plane writes | A refused draw leaves the last drawn bytes |
| Settled frame, presentation change | `SetWindow`, `ApplyPreset`, `SetInvert`, `SetColormap` | `prepare_table` sees a new `TableIdentity` and advances the generation in O(1) | The previous table is never served. A refused command leaves the presentation and the bytes |
| Settled frame, LUT install or remove | `accept_voi_lut` | `Presentation::table_identity` carries the descriptor's unique identity, so the table is invalidated | A refused wire installs nothing and the bytes stay |
| Settled frame, view change | Pan, zoom, rotate, flip, fit, resize | `GeometryKey` differs, so the geometry and the linear footprints rebuild | A refused resize preserves the raster generation and the bytes |
| Settled frame, same state twice | A repeated draw | The table, the geometry and the memo are reused | A fresh raster's bytes are the comparison, so a stale entry fails |
| Prefetched u16 frame | `cache_frame_u16` | The entry wraps the bulk slot's words in a fresh `Rc<Vec<u16>>`, charges sample bytes | A refused insert admits nothing and the old entry is displaced exactly as `Lru::insert` does today |
| Cold u16 commit | `commit_cached_frame_u16` | The display and the entry share one handle, no f32 plane is materialised | A length that is not one or three words per pixel refuses and the display is unchanged |
| Displayed frame, memory growth | wasm memory grows before a blit | `blit_presented` reads `memory.buffer` after the draw, so the view is fresh | A busy canvas or a disagreeing extent refuses and the last presented bytes stay |
| Render worker trap | A `show` in flight | The worker is replaced, the canvas rebound, the stack resent | A second trap refuses `trap`, a failed bind refuses `render-worker-unavailable` |
| Cache entry displaced | `cache_frame` of another content | The new entry is maskless and tableless | The displayed handle owns its samples, so the screen does not change |

The invariants that span consumers:

- The displayed handle owns its samples. A later eviction or a replacement under
  the key cannot change what the session draws
  (`crates/ocelli-cache/src/image.rs:531-539`).
- The table is served only for the `TableIdentity` it was resolved through.
- The memo is served only within the draw that stamped it
  (`crates/ocelli-render/src/cpu.rs:1029-1040`).
- The u16 wire is the same samples as the f32 wire or it is not sent. A frame
  with one non-exact sample reports length 0 and sends f32
  (`crates/ocelli-wasm/src/remote.rs:1660-1685`).

## Ownership, commit and recovery

| Resource or visible state | Acquired or staged by | Lifetime identity | Observable commit point | Failure and duplicate-operation behavior |
|---------------------------|-----------------------|-------------------|-------------------------|------------------------------------------|
| The displayed samples | `show_resident` takes `samples_shared()` | The `Rc` handle, not the cache key | The handle assignment, before any draw | A miss leaves the display as it was. A repeated show is a use of the same entry |
| The cache entry's samples | `commit_cached_frame`, `commit_cached_frame_u16`, `cache_frame`, `cache_frame_u16` | One `Rc` per holding, shared with the display on the cold u16 path | The `Lru::insert` admission | A refused insert hands the value back and admits nothing. A duplicate prefetch re-admits and reports `Displaced` |
| The preset table | The first nearest monochrome draw, 768 KiB (D-41) | The raster's lifetime, invalidated by generation | The first resolved entry of a generation | A presentation change advances the generation in O(1). A wrapped generation clears the table |
| The linear geometry and footprints | The first axis-aligned linear draw (D-41) | `GeometryKey` | The next draw after a key change rebuilds | A refused draw preserves the raster generation |
| The corner memo | The first linear monochrome draw that is not a masked Stops frame (D-41) | One draw's `linear_epoch` | The draw that stamped it | A later draw sees a new epoch and refills |
| The spare plane | `stash_plane` on a show or a source clear | The larger capacity wins | The next materialization | A small frame never shrinks it. A reader that asks for the plane gets the same samples |
| The u16 wire buffer | The first all-exact decode in the instance | The instance's lifetime, fixed address | The decode that writes it | Every decode zeroes the length before it writes the samples, so a decode refused before the u16 wire is written never reports the previous wire. A refusal after that point is unreachable for a staged frame, because the mask and VOI LUT wires are reserved to their computed maxima (`crates/ocelli-wasm/src/remote.rs:406`, `:1802-1806`) |
| The transient `ImageData` | `blit_presented` | One presented frame | The successful `put_image_data` | A busy canvas or extent mismatch refuses and keeps the last presented bytes |
| The decode pool's slot 0 warm message | `warmStackDecoder` | Once per pool | The first show | A custom factory owns its workers and is never warmed |

Equal arguments do not prove a no-op. An identical `show_resident` of the same
entry is a use and moves no sample. An identical `cache_frame` re-admits and
reports `Displaced`. An identical draw of the same state reuses the table and
writes the same bytes.

For the cached table, every input that determines validity is in
`TableIdentity`: the colormap, the invert flag, stage 1's rescale bits or the
LUT's unique identity and descriptor fields, and stage 2's window bits or the
LUT's identity and fields (`crates/ocelli-viewport/src/presentation.rs:119-133`
and `:320`). For the geometry, every input is in `GeometryKey`: the 14 view
bits, source, target, device extent and DPR. A refused command must not replace
the last usable presentation or view, and the tests below draw a valid state, a
changed state and a valid retry.

## Numbered acceptance inventory

| ID | Trigger and expected behavior | Test / observation | Wrong implementation rejected | Evidence stage / owner |
|----|-------------------------------|--------------------|-------------------------------|------------------------|
| AC1 | A settled nearest mono draw on a 512 by 512 frame writes bytes equal to a fresh raster's draw of the same state | `the_same_state_twice_writes_the_same_bytes` and `fresh_draw` (`crates/ocelli-render/tests/cpu_cache_identity.rs:221-235`, `:209`) | A table served across a state change | Implementation |
| AC2 | Every input that changes the table's answer is not served from it: window centre, width, LINEAR_EXACT, SIGMOID, LUT install, removal, replacement, invert, colormap, source content, mask, and a reallocated LUT at a freed address | The twelve `*_is_not_served_from_the_table` tests in `cpu_cache_identity.rs:237-645`, the four stage 1 and output range tests `a_rescale_slope_change_alone_is_not_served_from_the_table`, `a_rescale_intercept_change_alone_is_not_served_from_the_table`, `an_output_range_minimum_change_alone_is_not_served_from_the_table` and `an_output_range_maximum_change_alone_is_not_served_from_the_table`, and `an_interacting_window_change_is_not_served_from_the_table` | A key missing one input, or an address used instead of the descriptor identity | Implementation |
| AC3 | Every geometry key field the public API can vary alone changes the geometry and rebuilds it: the source grid, the target extent, the device extent, the device pixel ratio, and the view fields pan x and y, zoom, rotation, horizontal and vertical flip, column and row spacing, column and row index shift, anchor x and y, and fit scale. `fitted` cannot be isolated, because `View::fit` is its only setter and it writes `fitted`, the anchor and the scale together, so no reachable pair of views differs in that bit alone. Interpolation is not a key field: `set_interpolation` selects the nearest or linear geometry, and a change is rejected by `an_interpolation_change_is_not_served_from_the_table`. | The seventeen isolated `*_change_alone_is_not_served_from_the_geometry` tests (`cpu_cache_identity.rs:793-1029`), each holding every other key field fixed and comparing the reused draw with a fresh raster, plus `a_source_shape_change_is_not_served_from_the_geometry` and its neighbours | A geometry key missing the source grid, the target extent, the device extent, the DPR, or any one view field, and a key that serves geometry built for another field | Implementation |
| AC4 | `floor_fraction` agrees with the previous binary search on every f32 bit pattern and all 13 limits | `floor_fraction_agrees_on_every_f32_pattern` (`crates/ocelli-render/src/interpolation.rs:564`), run with `--ignored` because it is minutes in release | A rounding or `<=` change at a limit | Implementation |
| AC5 | Every 16-bit container unpacks to the same `Stored` as the generic loop, exhaustively | `every_sixteen_bit_container_unpacks_identically` and `every_sixteen_bit_shape_unpacks_a_whole_frame_identically` (`crates/ocelli-pixel/src/stored_pixel.rs:904`, `:954`) | A sign extension or Bits Stored mask change | Implementation |
| AC6 | The histogram auto window equals the pool on the fast subset, strided frames, a whole-histogram left-out frame, a first-seen-zero tie, negative zero and two thousand random frames | `histogram_route_matches_the_pool_on_the_fast_subset`, `histogram_route_matches_the_pool_on_strided_frames`, `histogram_route_keeps_the_first_seen_zero_on_the_left_out_max_tie`, `histogram_route_matches_the_pool_on_a_whole_histogram_all_left_out`, `negative_zero_is_left_out_by_the_histogram_route`, `histogram_route_matches_the_pool_on_two_thousand_random_frames` (`crates/ocelli-pixel/tests/auto_window_histogram.rs:141-390`) | A histogram index that rounds differently from `exact_f32_integer` | Implementation |
| AC7 | The percentile window over the stage one samples equals the frame route bit for bit, including the exact prefix at the stride boundary and a short scratch refusal | `random_frames_agree_bit_for_bit`, `the_trial_pt_slice_agrees`, `windows_compare_by_bits`, `exact_prefix_at_the_stride_boundary_is_the_same`, `short_scratch_is_the_same_refusal` (`crates/ocelli-pixel/tests/percentile_window_samples.rs:295-367`, `:262`, `:272`) | A rank or stride change on the samples route | Implementation |
| AC8 | A cold u16 commit draws every f32 commit byte, answers the same stored samples and last frame, and clears a stale plane a reader would answer | `the_cold_u16_commit_draws_every_f32_commit_byte`, `the_cold_u16_commit_answers_the_same_stored_samples_and_last_frame`, `the_cold_u16_commit_draws_the_same_rgb_and_converted_bytes`, `a_u16_commit_clears_the_stale_plane_a_reader_would_answer`, `a_u16_commit_after_an_rgb_draw_never_draws_the_stale_plane` (`crates/ocelli-wasm/src/session.rs`, `mod tests`) | A compact entry drawn without the restore's `f32::from` | Implementation |
| AC9 | A resident show draws the same bytes as the restore, a show over a displaced displayed frame draws the new content's samples, and a colour cine reuses one plane across shows | `resident_show_draws_the_same_bytes_as_the_restore`, `a_resident_show_over_a_displaced_displayed_frame_draws_the_new_contents_samples`, `a_colour_cine_reuses_one_plane_across_shows_and_draws` (`crates/ocelli-wasm/src/session.rs:5274`, `:8076`, `:5433`) | A resident show that restores into a stale plane, or that keeps the displaced displayed frame's samples | Implementation |
| AC10 | `compact_word` admits exactly the u16 range and refuses non-finite and signed values, and the compact charge stays the sample bytes | `compact_word_admits_exactly_the_u16_range`, `compact_word_refuses_non_finite_and_signed_values`, the compact charge tests (`crates/ocelli-cache/src/image.rs:1431-1470`) | A compaction that admits a signed or fractional sample | Implementation |
| AC11 | The staged identity wire is the triple joined by a backslash, and the direct-copy staging path is the word round trip byte for byte | `the_staged_identity_wire_is_the_triple_joined_by_backslash` (`crates/ocelli-wasm/src/remote.rs:3358`), `the_direct_copy_is_the_same_bytes_as_the_word_round_trip`, `the_direct_copy_refuses_exactly_what_the_word_round_trip_refused`, `the_staged_value_matches_the_word_round_trip_through_the_parser` (`crates/ocelli-wasm/src/decode_support.rs:356-530`) | A presize that changes the delimiter order | Implementation |
| AC12 | The decoded samples match the recorded digest, so a changed sample byte anywhere in the frame fails by name | `the_decoded_samples_match_the_recorded_digest` (`crates/ocelli-wasm/tests/decode_equiv.rs:194`) | A staging or unpack change that moves one byte | Implementation |
| AC13 | The render worker commits a shown u16 frame through the u16 export and not the f32 one, caches a prefetched u16 frame through `cache_frame_u16`, refuses a u16 length that is the f32 length, a disagreeing buffer and meta, and a colour frame with the one-sample length, and refuses a frame with no `sampleFormat` | `commits a shown u16 frame through the u16 export and not the f32 one`, `caches a prefetched u16 frame through cache_frame_u16`, `refuses a u16 frame whose length is the f32 length`, `refuses a u16 frame whose buffer and meta disagree`, `commits a three-samples-per-pixel u16 frame at pixels * 12 / 2 bytes`, `refuses a colour u16 frame carrying the one-sample-per-pixel length`, `refuses a frame with no sampleFormat rather than defaulting it to f32` (`packages/core/src/stack-render.worker.test.ts:996-1102`) | A u16 wire read as f32, or an absent form defaulted in the render worker | Implementation |
| AC14 | The decode worker posts half the f32 wire named u16 with the facts length unchanged, and the f32 wire named f32 when the decode reports no u16 wire | `posts half the f32 wire, named u16, with the facts length unchanged`, `posts the f32 wire, named f32, when the decode reports no u16 wire` (`packages/core/src/stack-decode.worker.test.ts:781`, `:803`) | A length-only inference of u16 | Implementation |
| AC15 | The bulk sink writes a u16 wire only through the u16 export, defaults an absent handoff form to f32, and refuses an odd length and a foreign form before any allocation, and a sink without the u16 export after the copy with the slot released and nothing committed | The `bulk.test.ts` cases including `defaults an absent handoff sampleFormat to f32`, and `acceptTransferredFrame`'s refusal paths (`packages/core/src/bulk.ts:611-661`) | A u16 wire committed through the f32 export, or an absent form refused on the handoff path | Implementation |
| AC16 | The stack view does not serialise the stack again on an index-only re-render, forwards an entry, display, window or pan that gains an unknown own key in place, and records the same calls across same, equal, changed and mutated entries and displays | `does not serialise the stack again on an index-only re-render`, `forwards an entry that gains an unknown own key in place`, `records the setStack and show calls across same, equal, changed and mutated entries`, `records the setDisplay calls across same, equal and mutated displays`, `forwards a display, window or pan that gains an unknown own key in place` (`packages/react/src/OcelliStackView.test.tsx`) | A `WeakMap` key that ignores a mutated entry or display | Implementation |
| AC17 | The decode pool starts one stock worker, starts every slot eagerly when a factory or an explicit count is given, warms the stock factory's slot 0 once on the first show, never warms a custom factory, and refuses a construction failure and a second render connection failure without dispatching a demand | `warms stack decoder workers once and skips custom workers`, `warms the stock factory's slot 0 once for an explicit count`, `posts warm once to slot 0 on the first show, and nothing on a second show`, `starts two workers on a 2-core host, each told the auto rule`, `refuses on worker construction failure without touching render worker and retries in the same slot`, `refuses on second render connection failure without dispatching a demand and retries in the same slot` (`packages/core/src/stack-workers.test.ts:112`, `:146`, `:268`, `:66`, `:170`, `packages/core/src/stack-view.test.ts:835`) | A pool that starts every slot eagerly, warms a custom worker, or never warms the stock factory on the first show | Implementation |
| AC18 | The CPU canvas blit presents the drawn bytes and the counts follow the fresh-view design, with no `ImageData` retained at bind | `node packages/core/cpu-canvas.mjs` (the mode worker's `assertPresented`, `assertRefused` and the `color.bind.imageDelta` count, `packages/core/cpu-canvas.mjs`) | A cached view that detaches at a memory growth | Integrated, operator's host |
| AC19 | All ten stack modes pass on the promoted tree: the default, `--dpr`, `--dpr-change`, `--session-clear`, `--cine`, `--memory`, `--overlay`, `--overlay-skew`, `--release` and `--part10-url` | `node packages/core/browser/stack.mjs` once per mode (`packages/core/browser/stack.mjs:65`) | A present path that changes a pixel or a mode that regresses | Integrated, operator's host |
| AC20 | The wasm boundary suite passes, including the generated offsets, the ring stride, the enum bytes, the stale-ticket refusals and the snapshot round trip | `npm test -- boundary.wasm.test.ts` (`packages/core/src/boundary.wasm.test.ts:314-884`) | A new export or wire field that moves a generated offset | Integrated |
| AC21 | The oracle comparison is unchanged at 74 judged views | `bin/ocelli.sh oracle` on the equipped host | A raster change that moves a judged view | External, operator |
| AC22 | Both wasm modules are inside their recorded ceilings: render 2,207,285 bytes times 1.05 is 2,317,649.25, decode 2,557,924 bytes times 1.05 is 2,685,820.2 | `python3 scripts/pin_and_size_check.py --with-size` | A size re-baseline smuggled in as a fix | Integrated |
| AC23 | The `stack.mjs --memory` bounds are unchanged: budget 131072, 16384 bytes per 64 by 64 frame, and linear memory growth over the second 100 shows at most one frame's bytes | `node packages/core/browser/stack.mjs --memory` (`packages/core/browser/stack.mjs:1482-1526`) | A retained preset table or memo charged into the render worker's linear memory | Integrated, operator's host |
| AC24 | The matched trial batch against Cornerstone on the equipped Linux host records CPU ms per image, p95 and fps for CT/CT and CT/PT at DPR 1 and 2, and the promoted tree is not worse than the pre-change tree: 27.77 against 32.72 at DPR 1 CT/CT, 27.21 against 32.16 at DPR 1 CT/PT, 34.14 against 36.64 at DPR 2 CT/CT and 33.26 against 35.46 at DPR 2 CT/PT, every run at 30 fps with zero skipped | The 2026-12-16 batch record in `/data/projects/ocelli/.claude/scratch/F-322-progress.md` section "2026-12-16 13:46", and the dated section in `docs/lld/benchmarks.md` | A CPU claim made from a dev profile, an unmatched DPR, or a warm cold-start | Recorded, operator's host, 2026-12-16 |
| AC25 | No tolerance, reference image, threshold or existing assertion value is changed by the promotion, except the operator-approved `cpu-canvas.mjs` `ImageData` count. Four F-323 and F-324 assertions read the entry through `restore_into` instead of `entry.samples()`, with the expected values unchanged | `git diff d84e93ab exp/f322-final-a` over test files, reviewed line by line | A test edited to make a byte comparison pass | Integrated, independent reviewer |
| AC26 | The port keeps F-323's relabel guard and F-324's re-cache carry as the base has them, and adds the `spare_plane` reuse and the samples charge from `15624668` | `keep_voi_lut` still refuses unless the adopted payload is the displayed frame's and the entry answers for the same content and extent (`session.rs:1235`), the carry still attaches the resident entry's mask and VOI LUT item by their shared handles (`session.rs:668-682`), and `spare_plane` (`session.rs:185`) and the sample-bytes charge (`image.rs:684-700`) are added lines | F-325 changing or dropping F-323's guard, or F-324's carry | Implementation |
| AC27 | Every `F-322`, `F-323`, `F-324` and `F-325` tag in the promoted diff names the story that lands the code | The added-line tag census over `git diff d84e93ab exp/f322-final-a`, reviewed | A comment that credits a done story or an unallocated one | Implementation |
| AC28 | A refused draw, a refused cache insert and a refused u16 length each preserve the last drawn bytes, and a valid retry draws | The session refusal tests beside the resident and u16 tests | A refusal that publishes a partial frame | Implementation |
| AC29 | The optional onepost area is out: the 2026-12-16 matched batch measured final-b (onepost) at 28.00 ms per image against final-a's 27.77 at DPR 1 CT/CT and 34.05 against 34.14 at DPR 2, within noise, so onepost stays on its branch and `docs/hld/21-worker-protocol.md:24` is unchanged | The 2026-12-16 batch record in `/data/projects/ocelli/.claude/scratch/F-322-progress.md` section "2026-12-16 13:46" | Taking onepost on a result within noise | Recorded, operator's host, 2026-12-16 |

## Approach

The change is a promotion, not a redesign. The smallest implementation is the
experiment tree as it stands, ported onto the base that already holds F-323 and
F-324, plus the comment relabel and the verification evidence. No experiment is
re-litigated here.

### Experiment inventory

`git log --oneline d84e93ab..exp/f322-final-a` prints 56 commits: 36 non-merge
commits and 20 merges (`git log --oneline --no-merges ... | wc -l` and
`git log --oneline --merges ... | wc -l`). `ffe97ca9` is the S53.1 verification
commit and changes no tracked file (`git show --stat ffe97ca9` is empty).

| Area | Commits |
|------|---------|
| A, raster cache and settled nearest path | `07663dca` cached raster value table and geometry, `b8d951bd` raster table key without LUT clones, `6efc48e7` unique LUT identity and reused geometry buffers, `c851d6a2` tighter nearest loop and hoisted linear footprints, `deb91b3a` rustfmt |
| B, fast linear raster | `bd15395f` cached geometry and corner memo for the linear raster, `d94ab292` O(1) floor_fraction, `3121b927` key the linear memo by the full texel index |
| C, wide preset table | `9e126351` key the CPU preset table over every 16-bit integer |
| D, resident handle | `faf71299` draw a resident frame from the cache's shared samples, `379444cb` port compact u16 frame cache, `15624668` fix three findings from the resident review (F-323's relabel guard is already on the base and the port keeps it), `73e31e48` keep the frame charge at its sample bytes, `994b978f` align the merged u16 charge assertion with the sample-bytes charge, `f5de9bd5` compact fallback allocation |
| E, u16 handoff and u16 cold commit | `43b43e8a` hand exact u16 samples from decode to render worker, `5bddaaba` fix the u16 wire review smells, `b3700861` commit a u16 cold frame into the shared handle without the f32 plane, `274c55d1` fix the u16 cold commit review smells |
| F, decode fast paths | `63e5b257` borrow little-endian OW words at stage, `75808f5f` 16-bit unpack fast path and tight modality loop, `40e4eb4e` histogram auto window selection, `c655abdf` single-pass auto window histogram, `4b90a713` auto window review fixes, `3f95f2f6` decode review fixes and fast-path entry tests, `e37f0de5` percentile window from stage one samples, `f5de9bd5` exact percentile prefix, `8fed6832` reuse one body-read scratch per decode worker |
| G, identity string | `e2f52ab2` presize staged identity wire |
| H, fresh ImageData per presented frame | `4717f9a1` zero-copy blit view and reused drain buffers (superseded), `4be0cff5` Revert, `57e9f4df` blit a fresh ImageData view per presented frame |
| I, worker startup and React keys | `e46dd6ad` Experiment base, F-322 startup patch, `26405274` cache the stack view's per-render keys |
| J, build profile and harness | `7e515ab5` per-package opt-level for render and pixel, `7b891e61` keep the rows a failed cine check judged |
| K, optional onepost, not in this diff | `49fe9286`, `b26707cd`, `581edb01` |
| Merges, structural | `f734d031`, `4a7c92a6`, `ae5ee65d`, `5170c871`, `c8c37a61`, `1a4a76b1`, `47ad8c7b`, `a2b026bd`, `e24dcaee`, `321eb93d`, `75e33de7`, `2a62a5ef`, `0af5c89a`, `e8e389da`, `dbaee06d`, `2c8848f2`, `5f8a0ffb`, `ff802b50`, `6b672dee`, `d08a36a7` |
| No tracked change | `ffe97ca9` S53.1 verification record |

### Area A, raster cache and settled nearest path

**What changes.** `CpuRaster` keeps a value-to-RGBA table of 98,304 entries
(`PRESET_ENTRIES`, 786,432 bytes, `crates/ocelli-render/src/cpu.rs:31-45`),
resolved lazily per generation and invalidated in O(1) by advancing
`table_generation`. It keeps the settled nearest geometry (`mono_geometry`)
keyed by `GeometryKey`, and the column tiles and row scans survive a draw. The
LUT key became `Presentation::table_identity`, a cheap `Copy` value that names
each LUT by its process-wide unique descriptor identity rather than its buffer
address (`crates/ocelli-viewport/src/presentation.rs:119-133`). The nearest
loop was tightened and the linear footprints hoisted, and the build gained a
per-package `opt-level = "s"` for `ocelli-render` (`Cargo.toml:249-253`).

**Files.** `crates/ocelli-render/src/cpu.rs`,
`crates/ocelli-viewport/src/presentation.rs`,
`crates/ocelli-viewport/src/view.rs`, `crates/ocelli-pixel/src/lut.rs`,
`crates/ocelli-wasm/src/session.rs`, `crates/ocelli-render/tests/cpu_cache_identity.rs`,
`Cargo.toml`.

**Bit identity.** The table is a memo of a pure function. `TableIdentity`
(`presentation.rs:132-138`) carries the colormap, the invert flag, stage 1's
rescale bits or the LUT's unique identity with its entry count, bits per entry,
declared count and first mapped input, and stage 2's window bits or the LUT's
same fields. Its doc comment states the contract: equality means every entry
resolved through one presentation is the entry the other resolves
(`presentation.rs:119-131`). The descriptor identity is a process-wide counter
that is never reused, so a freed buffer reallocated at the same address cannot
compare equal (`presentation.rs:64-72`). A change advances the generation,
which invalidates all 98,304 entries at once (`cpu.rs:1972-1990`). The geometry
is a memo of the same inverse: `View::cache_key` names the 14 fields the
inverse reads (`view.rs:214-230`) and `GeometryKey` adds source, target, device
extent and DPR (`cpu.rs:133-147`). A cached entry can only be served when every
input that determines it is equal, so the written bytes are the bytes a fresh
raster writes for the same inputs.

**Tests.** `crates/ocelli-render/tests/cpu_cache_identity.rs` names the
identity cases one input at a time. `fresh_draw` (`:209`) opens a brand-new
raster so the cache is empty, and `the_same_state_twice_writes_the_same_bytes`
(`:221`) asserts the cached second draw equals both the first draw and the
fresh draw. The `*_is_not_served_from_the_table` cases (`:237-645`) and the
`*_is_not_served_from_the_geometry` cases are the negative controls, and the
seventeen `*_change_alone_is_not_served_from_the_geometry` cases (`:793-1029`)
change one geometry key field at a time with every other field held.
`a_draw_after_invalidate_table_matches_a_fresh_draw` (`:646`) exercises the
explicit hook, which every construction path in this workspace makes redundant,
so it proves the drawn bytes and not that the hook alone saves the frame.

**Commit message record.** `git log -1 --format=%B 07663dca` and `b8d951bd`
print a subject and an empty body, so no mutation proof and no measurement are
recorded in either commit message. `git log -1 --format=%B 6efc48e7` prints
only the `Co-Authored-By` trailer. The mutation proof is recorded instead in
the F-322 progress note at
`/data/projects/ocelli/.claude/scratch/F-322-progress.md:63-67`: a mutation
replacing cached values with black failed the fitted-nearest test with exit
101, and the repaired suite passed. The measured gain there is a browser
profile of the wasm draw, median 3.30 to 2.10 ms per frame
(`F-322-progress.md:386-388`), recorded, not re-measured.

### Area B, fast linear raster

**What changes.** The linear draw keeps its per-axis footprints and per-column
and per-row geometry on `LinearGeometry` (`cpu.rs:711`), keyed like the nearest
geometry, and a per-draw corner memo `display_memo` of one chain output per
source texel (`cpu.rs:1029-1040`). `floor_fraction` became an O(1) read off the
binary32 grid in place of a binary search per corner
(`crates/ocelli-render/src/interpolation.rs:317`). The memo is keyed by the
full texel index, so two texels never share an entry (`3121b927`). The
complement `1.0 - fraction` is computed where the footprint is, from the same
`1.0` and the same fraction the loop used (`cpu.rs:173-186`). Beside the memo,
`CornerCarry` (`cpu.rs:251-277`) keeps the four corner values one target pixel
blended so the next pixel drawn reuses them: all four when it reads the
same texel, two of them when it reads the next column, or the previous one on
a mirrored row. Its entry carries
the row, the column and both neighbour flags, so a carried value is the float
the corner read would produce, and the carry never serves a corner from
another source row. `linear_mono_is_byte_identical_on_every_small_extent`
sweeps every small extent so each neighbour flag equality comparison is
pinned.
`linear_mono_is_byte_identical_on_thin_and_one_axis_integer_extents` pins the
two edge guards.

**Files.** `crates/ocelli-render/src/cpu.rs`,
`crates/ocelli-render/src/interpolation.rs`, `crates/ocelli-render/src/colour.rs`,
`crates/ocelli-render/tests/cpu_linear_timing.rs`.

**Bit identity.** `floor_fraction` is the greatest index below `limit` whose
binary32 image does not exceed `value`, which is what the previous search
returned (`interpolation.rs:311-316`). The exhaustive test is the argument, not
a sample. The footprint's `complement` is the identical subtraction at the
identical inputs, so `blend_four`'s weights are the same bits
(`cpu.rs:173-186`). The memo stores one resolved chain output per source texel
and is served only within the draw that stamped it, so two pixels that read the
same texel read the same memoised value and two texels never collide.

**Tests.** `floor_fraction_agrees_on_every_f32_pattern`
(`interpolation.rs:564`) compares every `f32` bit pattern against the search
for all 13 limits, which its own comment states is `2^32 * 13` comparisons
(`:557-558`). It is `#[ignore]`, so the gate must run it with `--ignored`.
`floor_fraction_agrees_on_the_edges` (`:479`) and
`floor_fraction_keeps_the_coarse_grid_answers` (`:522`) are the cheap
controls. `crates/ocelli-render/tests/cpu_linear_timing.rs` is the timing
instrument and not an identity test.

**Commit message record.** `git log -1 --format=%B bd15395f` records "Bytes
identical on every pinned case. 512 by 512 linear 2.2 to 3.6 times faster
natively", recorded, not re-measured. `git log -1 --format=%B d94ab292` and
`3121b927` print a subject and an empty body, so no mutation proof is recorded
in those commit messages. The progress note records `d94ab292` as exhaustive
over all `2^32` f32 patterns for 13 limits and linear 41.0 to 23.3 ms native
(`F-322-progress.md:383-385`), recorded, not re-measured.

### Area C, wide preset table

**What changes.** The per-draw 16 KiB cache of 12-bit results became a
per-raster table over every 16-bit integer. `PRESET_KEY_MIN = -32_768`,
`PRESET_KEY_MAX = 65_536`, `PRESET_ENTRIES = 98_304`, one 8-byte
`PresetEntry` each, 786,432 bytes, with compile-time asserts
(`cpu.rs:31-45`). The table is `None` until the first nearest monochrome draw (D-41), so a
raster that only draws colour never allocates it, and the allocation is the
raster's initial reservation and is not counted as a growth
(`cpu.rs:993-1006`). Entries are filled lazily per generation.

**Files.** `crates/ocelli-render/src/cpu.rs`,
`crates/ocelli-render/tests/cpu_preset_timing.rs`.

**Bit identity.** `preset_key` admits a sample only when it is an exact integer
in the key range, and every accepted key resolves through the same
`rgba_of_preset` the uncached path calls (`cpu.rs:2942-3045`). The table is
therefore a memo of the same function at the same input, not a second
arithmetic. `compact_word` admits exactly `0..=65535`
(`crates/ocelli-cache/src/image.rs:519-528`), so the whole compact range is
keyable, and signed CT reaches `-32768`. The compile-time assert ties the key
range to the entry count, so a key outside the range cannot index the table
(`cpu.rs:42-45`).

**Tests.** The in-module `preset_key_identity` tests include
`every_sixteen_bit_integer_matches_the_full_chain`,
`nearest_draw_on_sixteen_bit_data_matches_the_full_chain` and
`the_key_range_covers_signed_and_unsigned_sixteen_bit` (`cpu.rs`, the
`preset_key_identity` module). `crates/ocelli-render/tests/cpu_preset_timing.rs`
holds `preset_table_timing_on_real_sixteen_bit_data`, a timing instrument.

**Commit message record.** `git log -1 --format=%B 9e126351` records "Bytes
identical for every i16 and u16 under six presentations. Signed CT draw 4.21 to
0.36 ms native at 512 by 512", recorded, not re-measured. The message records
no mutation proof. The progress note records the review's exhaustive `2^32`
key check as clean (`F-322-progress.md:438`), recorded, not re-measured.

### Area D, resident handle

**What changes.** The committed frame's samples moved behind a reference count.
`CommittedFrame<S = Vec<Stored>>` (`crates/ocelli-cache/src/image.rs:410`)
became `CommittedFrame<CompactSamples>`, with
`CompactSamples::Full(Rc<Vec<Stored>>)` and
`CompactSamples::U16(Rc<Vec<u16>>)` (`image.rs:531-545`). `new_compact` fills
the compact arm only when every sample is an exact unsigned integer in
`0..=65535`, growing the compact buffer lazily from empty
(`image.rs:587-615`). `samples_shared` hands a caller a second handle without
copying a sample (`image.rs:660`). `Session::show_resident`
(`session.rs:1357`) adopts that handle into `displayed` and leaves
`stored_samples` empty, materializing a plane only if a reader asks
(`session.rs:2335-2350`). The plane a show or a source clear moves aside goes
into `spare_plane` (`session.rs:185`, `take_plane` `:2789`, `stash_plane`
`:2799`), so a colour cine of same-size frames allocates nothing after its
first frame. The charge stays the sample bytes, with the mask and table charges
beside them, and the shared holding's own counters are not charged
(`image.rs:673-700`).

**Files.** `crates/ocelli-cache/src/image.rs`, `crates/ocelli-cache/src/lib.rs`,
`crates/ocelli-cache/tests/image_cache.rs`, `crates/ocelli-wasm/src/session.rs`,
`crates/ocelli-render/src/cpu.rs`, `crates/ocelli-render/src/lib.rs`.

**Bit identity.** A compact draw reads `f32::from(word)`, which the doc comment
states is the value `CommittedFrame::restore_into` writes for the same word, so
the session needs no per-frame restore copy before a draw
(`cpu.rs:205-243`, `MonoSource::Compact`). The full arm holds the original
`Vec<Stored>` byte for byte (`image.rs:531-539`). The displayed handle owns its
samples, so an eviction or a replacement under the key cannot change what the
session draws, and the same samples are drawn either way. The charge is the
same sample bytes before and after the compact form, because the sample count
does not change.

**Tests.** `resident_show_draws_the_same_bytes_as_the_restore`
(`session.rs:5270`) compares a resident show's draw against a restore's.
`a_colour_cine_reuses_one_plane_across_shows_and_draws` (`session.rs:5429`)
asserts the reuse and the bytes. `show_resident_restores_a_fallback_frame_bit_for_bit`
(`:5212`) and `show_resident_displays_and_stale_refuses` (`:5151`) are the
existing controls. `crates/ocelli-cache/src/image.rs` `mod compact_tests` holds
`compact_word_admits_exactly_the_u16_range` (`:1431`),
`compact_word_refuses_non_finite_and_signed_values` (`:1451`) and
`compact_allocation_timing` (`:1525`). The port's carry into the cache is proved
by `cache_frame_u16_keeps_the_resident_frames_mask_on_a_same_content_recache`
(`session.rs:9860`) and
`cache_frame_u16_keeps_the_resident_frames_voi_lut_on_a_same_content_recache`
(`session.rs:9893`), which are F-324's re-cache carry reaching the u16 arm. Each
is red without the carry.

**Commit message record.** `git log -1 --format=%B faf71299` records "Show plus
draw 673 to 297 us native, bytes identical", recorded, not re-measured, and
records no mutation proof. `git log -1 --format=%B 379444cb`, `73e31e48` and
`994b978f` print a subject and an empty body. `git log -1 --format=%B 15624668`
records the three findings but no proof and no number. The progress note
records `faf71299` as "show+draw 673 to 297 us native"
(`F-322-progress.md:436-437`), recorded, not re-measured.

**The base already holds F-323 and F-324.** Commit `15624668` carries three
findings. F-323 landed the first, the relabel guard, as `c0b6c3a7`, and F-324
landed the re-cache carry as `5b0ca350`. The port starts from `5b0ca350`, so it
keeps both: `keep_voi_lut` refuses unless the adopted payload is the displayed
frame's and the entry answers for the same content and extent
(`session.rs:1235`), and `cache_frame_with_format` carries a resident entry's
mask and VOI LUT item by their shared handles (`session.rs:668-682`). F-325 adds
the other two findings, the `spare_plane` reuse and the samples charge, and the
resident show from `faf71299`, around them. No F-323 or F-324 code is
subtracted or re-landed.

### Area E, u16 handoff and u16 cold commit

**What changes.** A decode whose samples are all exact unsigned integers in
`0..=65535` writes the same frame as one little-endian word per sample into a
reserved wire buffer, and reports its length and address
(`crates/ocelli-wasm/src/remote.rs:1659-1690`, `sample_u16_ptr` `:3239`,
`sample_bytes_u16` `:3247`). The buffer is reserved once per decode instance
and never resized, so no per-frame allocation belongs to it. The decode worker
sends it with `sampleFormat: "u16"` on the frame message and half the f32
length, or sends the
f32 wire named `"f32"` when the length is 0
(`packages/core/src/stack-decode.worker.ts:443-471`). The render worker
commits it through `commit_cached_frame_u16` or `cache_frame_u16`, which build
the compact entry from the caller's words with no eligibility pass of their
own (`session.rs:3092`, `:3177`, `bulk.ts:470-499`). The cold commit
`remember_u16_frame` wraps the words once in the `Rc` the display and the entry
share, so no `Stored` plane is materialised (`session.rs:1773`). Every decode
zeroes the length before it writes the samples, so a decode refused before
the u16 wire is written never reports the previous wire (`remote.rs:1463`).

**Files.** `crates/ocelli-wasm/src/remote.rs`,
`crates/ocelli-wasm/src/session.rs`, `crates/ocelli-cache/src/image.rs`,
`crates/ocelli-cache/src/lib.rs`, `crates/ocelli-wasm/tests/remote_independent.rs`,
`packages/core/src/bulk.ts`, `packages/core/src/index.ts`,
`packages/core/src/stack-decode.worker.ts`,
`packages/core/src/stack-render.worker.ts`, and their tests.

**Bit identity.** The wire is written by `write_u16_wire`, one word per sample
from the same `Stored` values the f32 wire writes. A sample that is not an
exact unsigned integer makes the length 0, so the frame takes the f32 wire and
no u16 form exists for it. On the render side the words are the compact form
`new_compact` would have produced, and a draw reads `f32::from(word)`, which is
the value `restore_into` writes. The charge stays the sample bytes, so the
`stack.mjs --memory` bound is unchanged. The two lengths are cross-checked in
the decode worker (`u16Len === sampleLen / 2`), so a disagreement sends the
f32 wire named `"f32"` rather than a u16 wire of the wrong length (`falls back
to the f32 wire when the reported u16 length is not half the f32 one`).

**Tests.** `crates/ocelli-wasm/tests/decode_equiv.rs:194` pins the decoded
samples' digest. `crates/ocelli-wasm/tests/remote_independent.rs` holds the
independent decode checks added by `f5de9bd5`. The session tests named in AC8
and the worker tests named in AC13 and AC14 are the handoff's proof.
`packages/core/src/bulk.test.ts` covers the sink's u16 refusals.

**Commit message record.** `git log -1 --format=%B 43b43e8a` records "Native
accept plus cache 821 to 624 us, decode handoff 857 to 509 us per 512 by 512
slice", recorded, not re-measured, and records no mutation proof.
`git log -1 --format=%B 5bddaaba`, `b3700861` and `274c55d1` print a subject
and an empty body. The review findings those commits fix are named only by
their subjects.

### Area F, decode fast paths

**What changes.**

- **Staging.** `StagedDecode::stage_parsed` borrows the little-endian OW words
  at stage instead of re-serialising them, and the transfer-syntax UID is
  borrowed rather than copied (`remote.rs:962-1000`). The direct-copy tests sit
  in `crates/ocelli-wasm/src/decode_support.rs:356-530`.
- **Unpack.** `StoredPixelDescription::unpack` takes a `Word16` word loop for a
  16-bit container and `unpack_generic` for every other shape
  (`crates/ocelli-pixel/src/stored_pixel.rs:420-470`).
- **Modality.** The modality write became one tight loop
  (`write_modality_samples`, `remote.rs:2650`).
- **Auto window histogram.** `auto_window` first tries
  `auto_window_histogram`, a single-pass histogram over the fast subset, and
  falls back to the pool (`crates/ocelli-pixel/src/auto_window.rs:1011-1019`).
- **Percentile.** `positive_percentile_window_samples` ranks the already
  unpacked stage one samples instead of re-reading the frame bytes
  (`crates/ocelli-pixel/src/percentile_window.rs:231`, called at
  `remote.rs:1644`).
- **Body scratch.** The decode worker reuses one body-read scratch per worker
  (`packages/core/src/stack-decode.worker.ts`, `8fed6832`).
- **Identity string.** `identity_wire` writes into one pre-sized `String`
  instead of `format!`, the same bytes in the same order
  (`remote.rs:2979-2989`).
- **Review fixes.** `3f95f2f6` and `4b90a713` are the review repairs on the
  staging and auto-window paths and add the fast-path entry tests.

**Files.** `crates/ocelli-wasm/src/decode_support.rs`,
`crates/ocelli-wasm/src/remote.rs`,
`crates/ocelli-pixel/src/stored_pixel.rs`,
`crates/ocelli-pixel/src/auto_window.rs`,
`crates/ocelli-pixel/src/percentile_window.rs`,
`crates/ocelli-pixel/src/lib.rs`, `crates/ocelli-dicom/src/lib.rs`,
`crates/ocelli-wasm/Cargo.toml`, `crates/ocelli-core/Cargo.toml`,
`packages/core/src/stack-decode.worker.ts`, and the test files below.

**Bit identity.** Each path is a second way to compute a value that already
exists, and each has an exhaustive or two-thousand-frame comparison against the
original. The staging direct copy is byte-identical to the word round trip and
refuses exactly what the round trip refused
(`decode_support.rs:356`, `:448`). The word loop agrees with the generic loop
on every 16-bit container and every 16-bit shape. The histogram route equals
the pool on the fast subset and on two thousand random frames, and its index
function is `exact_f32_integer` checked on every bits pattern
(`auto_window.rs:1362`). The percentile samples route compares by bits. The
identity string is the same three UIDs and two delimiters, written by five
pushes into one exact reservation in place of one `format!`, and its test pins
the exact bytes (`remote.rs:3358`).

**Tests.** Named in AC5, AC6, AC7, AC11 and AC12, with the files
`crates/ocelli-pixel/tests/auto_window_histogram.rs`,
`crates/ocelli-pixel/tests/percentile_window_samples.rs`,
`crates/ocelli-wasm/tests/decode_equiv.rs`, and the in-module tests of
`stored_pixel.rs`, `auto_window.rs` and `decode_support.rs`.

**Commit message record.** Every one of `63e5b257`, `75808f5f`, `40e4eb4e`,
`c655abdf`, `4b90a713`, `3f95f2f6`, `e37f0de5` and `e2f52ab2`
prints a subject and an empty body under `git log -1 --format=%B`, so no
mutation proof and no measurement is recorded in any of those commit messages.
The progress note records the measured gains: stage 2.0 to 0.37 ms and the
samples digest pinned (`F-322-progress.md:395-397`), unpack 1.01 to 0.64 ms and
modality 0.44 to 0.15 ms (`:397-398`), auto window 3.50 to about 0.95 ms
(`:400`), PT about 1.9 times faster (`:411`). `8fed6832`'s own message records
"Browser per-slice p50 6.5 to 6.2 ms". All recorded, not re-measured.

### Area G, identity string

`e2f52ab2` is listed under Area F above because it is a decode-path change. Its
own section is not needed: it changes one function, `identity_wire`
(`remote.rs:2979-2989`), from `format!` into one exact reservation and five
pushes, and the test `the_staged_identity_wire_is_the_triple_joined_by_backslash`
(`remote.rs:3358`) pins the bytes. The commit message is empty, so no proof and
no measurement are recorded there. The change is internal and no LLD line names
`identity_wire`.

### Area H, fresh ImageData per presented frame

**What changes.** `blit_presented` (`crates/ocelli-wasm/src/canvas.rs:3007`)
builds one transient `Uint8ClampedArray` view over the presented bytes and one
`ImageData` wrapper, calls `put_image_data`, and keeps neither. The earlier
`4717f9a1` cached the view and reused drain buffers, and `4be0cff5` reverted it
because a cached view over wasm memory detaches at a memory growth and because
`packages/core/cpu-canvas.mjs` asserted one `ImageData` at bind. The operator
approved the fresh-view design and the count change on 2026-12-15
(`/data/projects/ocelli/.claude/scratch/F-322-progress.md:435`).

**Files.** `crates/ocelli-wasm/src/canvas.rs`,
`packages/core/browser/stack.mjs`, `packages/core/cpu-canvas.mjs`,
`packages/core/src/boundary.wasm.test.ts`,
`packages/core/src/stack-render.worker.ts`.

**Bit identity.** The view covers the presented bytes in wasm memory, the
bytes the retained `ImageData` used to receive as a copy. The bytes are the session's presented frame, which the
draw wrote, and the extent check refuses a length that disagrees with the
device extent (`canvas.rs:3011-3020`). The buffer is read after the draw, so
the view cannot detach mid-blit. `present-exp`'s 138 runs compared
`getImageData` against the source and found every variant identical for opaque
frames. That is a recorded observation, not this plan's measurement.

**Tests.** `node packages/core/cpu-canvas.mjs` (AC18) and the ten
`stack.mjs` modes (AC19). `boundary.wasm.test.ts` covers the generated offsets
and the ring stride (AC20).

**Commit message record.** `git log -1 --format=%B 57e9f4df` records "The bind
retains no ImageData ... Profile copy 0.8 to 0.0 ms, draw plus blit 3.3 to 2.7
ms per frame", recorded, not re-measured, and records no mutation proof.
`git log -1 --format=%B 4717f9a1` is empty. `4be0cff5` records only "This
reverts commit 4717f9a1...". The present-path measurement in
`/tmp/claude-1000/s/417646698672/scratchpad/runs/presentexp.log` records a
fresh view saving 24 percent at 512 and 27 percent at 1024, recorded, not
re-measured.

### Area I, worker startup and React keys

**What changes.** `openStackDecodePool` starts only slot 0 for the stock
default, creates later slots on demand, and warms slot 0's WASM instance once on
the first show through `warmStackDecoder`
(`packages/core/src/stack-workers.ts`, `e46dd6ad`). An explicit count or a
custom factory still starts every slot eagerly, so existing callers are
unchanged. `OcelliStackView` keeps one cached key per `entries` array and one
per `display` object in `WeakMap`s, keyed by the array object and the field
values, so an index-only re-render does not serialise the stack again
(`packages/react/src/OcelliStackView.tsx`, `26405274`).

**Files.** `packages/core/src/stack-workers.ts`,
`packages/core/src/stack-decode.worker.ts`,
`packages/core/src/stack-view.ts`, `packages/react/src/OcelliStackView.tsx`,
and their tests.

**Bit identity.** Neither change touches a pixel. The startup change moves when
a worker starts, not what it computes. The React key cache is a memo of a pure
function of each entry's `url` and `frame` and the validity of its own keys, and
an entry that gains an unknown own key is forwarded as invalid rather than
keyed by its known fields (`OcelliStackView.tsx`, `onlyFields`).

**Tests.** `packages/core/src/stack-workers.test.ts:66-143`, `:112`, `:241`
(AC17), and `packages/react/src/OcelliStackView.test.tsx` (AC16).

**Commit message record.** Both commit messages print a subject and no body
under `git log -1 --format=%B`, so no mutation proof and no measurement are
recorded. The progress note records the worker startup measurements as a
separate experiment (open 411.2 to 382.7 ms, CPU 1130 to 1010 ms at DPR 1,
`F-322-progress.md:284-288`), recorded, not re-measured, and that is the
startup patch this story carries.

### Area J, build profile and harness

**What changes.** `Cargo.toml:249-253` adds
`[profile.release.package.ocelli-render] opt-level = "s"` and
`[profile.release.package.ocelli-pixel] opt-level = 3`, inside the recorded
size ceilings. `tools/bench/src/stack_trial.mjs` keeps the rows a failed cine
check judged, in an ignored directory, and still fails the run
(`stack_trial.mjs:415-429`).

**Files.** `Cargo.toml`, `tools/bench/src/stack_trial.mjs`.

**Bit identity.** An opt-level changes code generation, not arithmetic. The
progress note records the node draw 10.5 percent faster with identical bytes
(`F-322-progress.md:419`), recorded, not re-measured. The harness change adds
no assertion and removes none.

**Tests.** AC22 for the size ceilings and AC24 for the matched batch.

**Commit message record.** `git log -1 --format=%B 7e515ab5` and `7b891e61`
print a subject and no body, so no proof and no measurement are recorded.

### Optional area, onepost

This area is separable and is **out** of the base promotion. The 2026-12-16
matched batch measured onepost's final-b within noise of final-a: 28.00 against
27.77 ms per image at DPR 1 CT/CT and 34.05 against 34.14 at DPR 2, so it stays
on its branch and AC29 is resolved as out.

- **Commits.** `49fe9286` carry the drained event ring on the frame reply,
  `b26707cd` fix the onepost review findings, `581edb01` fix the second onepost
  review findings. They sit on `exp/f322-onepost`, whose merge base with
  `exp/f322-final-a` is `2a62a5ef` (`git merge-base exp/f322-onepost
  exp/f322-final-a`), so taking them means merging them around the later areas
  rather than cherry-picking one commit.
- **What it changes.** The render worker drains the ring once per animation
  frame through a per-frame token, and the drained copy rides on the
  `presented`, `shown` or `cached` reply that follows the publish which armed
  it, transferred. A frame whose drain no reply carried is posted whole as one
  `events` message. The commit message of `49fe9286` states the gain as "one
  worker message per view instead of two" for a displayed cine frame.
- **Files.** `packages/core/src/stack-render.worker.ts`,
  `packages/core/src/stack-view.ts`, `packages/core/src/stack-render.worker.test.ts`,
  `packages/core/src/stack-view.test.ts`, and `docs/lld/public-api.md` in
  `581edb01`.
- **Bit identity.** The events are the same events, drained once per animation
  frame, so the ring's contents and order are unchanged. `b26707cd` states
  that rings dispatch in worker arrival order through one FIFO and that a reply
  never takes a second drain in one animation frame.
- **HLD conflict.** HLD section 24's line 24 is
  `render -> main : drained event ring [copy]`, and its block has no reply
  carrying the ring. The base promotion does not touch it. Taking onepost would
  change that line, so it would need a D-NN row in `docs/hld/DEVIATIONS.md`.
  The register's format is
  `| # | HLD says | We do | Why | Raised |`
  (`docs/hld/DEVIATIONS.md:16-17`), and the row it would need reads:

  ```text
  | D-NN | §24, `render -> main : drained event ring [copy]` | The drained ring rides on the `presented`, `shown` or `cached` reply, transferred, with at most one drain per animation frame and a standalone `events` post only for a frame no reply carried | One message per displayed frame instead of two, with the drain still once per animation frame, D4, and the ring's contents and order unchanged. The copy stays a copy, never a transfer of wasm memory | F-325 |
  ```

  The deviation must also say why section 14's "Drain once per animation
  frame" still holds, because onepost's own review fixes are about exactly
  that.
- **Evidence.** The 2026-12-16 matched batch recorded final-b against final-a
  at 28.00 against 27.77 ms per image at DPR 1 CT/CT and 34.05 against 34.14 at
  DPR 2, within noise. Onepost is out and AC29 is resolved as out.

### Dropped experiments and why

The named progress file, `/data/projects/ocelli/.claude/scratch/F-322-progress.md`,
records the wasm SIMD drop and the GPU tier drop. It does not mention bulk slot
reuse, ImageBitmap present or context flags. Those three are recorded in the
briefs and run reports under
`/tmp/claude-1000/s/417646698672/scratchpad/`, and are cited from there.

- **Wasm SIMD.** `5dfb3896` on `exp/f322-simd`, merged as `ae4f0010` and kept
  as `exp/f322-all2-with-simd`. The review found it replaces the inherited
  target rustflags, breaks the F-281 remap contract, and turns
  `scripts/tests/test_pin_and_size_check.py:2123` and `gate wasm` red. It also
  left the size gate comparing a SIMD module against a plain record, and
  release and pack record no variant. Promotion would need about nine code or
  guard edits, six doc edits and a stated browser floor, for about 0.15 ms per
  cold slice. Dropped by the operator's rule to keep only what helps
  (`F-322-progress.md:467-477`).
- **GPU tier row.** `85ba2ee9` on `exp/f322-gputier`, kept as
  `exp/f322-gputier-dropped`. It added `--ocelli-tier gpu` to
  `stack_trial.mjs`, resolved tier A on the Quadro P400, barely moved the CPU
  per image and matched the CPU row's opening RGBA exactly. The reason is
  D-36: `packages/core/src/stack-render.worker.ts:7` draws the CPU raster on
  every tier, so the row would have been a CPU row labelled tier A. A real GPU
  row needs GPU drawing in the packaged stack worker, which is a new story
  (`F-322-progress.md:443-454`).
- **GPU stack drawing.** Costed read-only and not started. The render module's
  size headroom is about 13,154 bytes, a minimal upload plus VOI and camera
  setup is +13,310, and the full graph draw is +325,342. A real attempt needs a
  size re-baseline under HLD A4 or a stack-only encoder, a GPU benchmark row, an
  oracle tier A and B parity run, and a device-loss and tier C fallback design
  (`F-322-progress.md:456-465`). Operator decision required. This is a dropped
  direction, not an experiment that ran.
- **Bulk slot reuse.** Run on `exp/f322-bulkreuse` from `exp/f322-all3` as a
  read-only trace. Its report
  (`/tmp/claude-1000/s/417646698672/scratchpad/runs/A1-bulkreuse.log`, REPORT)
  records "Files changed. None. This was read-only." and finds the resident
  path's per-frame waste is the rAF that fires after a reply already carried
  the drain, which onepost addresses, plus the cold path's 512 KiB malloc,
  memset and copy and the 1 MiB f32 plane fill, which the u16 cold commit
  removes. It produced no commit, so it is dropped as a separate area.
- **ImageBitmap present.** Variant D of the present experiment. Its report
  (`/tmp/claude-1000/s/417646698672/scratchpad/runs/presentexp.log`, REPORT)
  records 2.767 ms worker CPU per frame at 512 against 0.967 for the current
  path, 2.9 times worse, and 7.983 against 2.050 at 1024, 3.9 times worse.
  `transferToImageBitmap` was 1.167 against 0.967 at 512 and 2.250 against
  2.050 at 1024. Dropped because it is slower, recorded, not re-measured.
- **Context flags.** Variant C of the same experiment. `{alpha: false}` cost
  +0.033 ms at 512 and +0.350 at 1024. `{alpha: false, desynchronized: true}`
  cost 0.000 at 512 and +0.467 at 1024. `{willReadFrequently: false}` cost
  +0.150 at 512 and +0.183 at 1024, and it is the default. The same report
  found `alpha: false` would drop the visual alpha of a non-opaque frame.
  Dropped because none helps and one changes bytes for a non-opaque frame,
  recorded, not re-measured.

### Rejected alternatives

- Re-baselining the wasm size records to fit the promoted code. Rejected
  because a size record is a measurement, not a budget to move, and the
  measured tree already fits under the recorded ceilings.
- Taking onepost into the base promotion. Rejected because the 2026-12-16
  matched batch measured it within noise of final-a (28.00 against 27.77 ms per
  image at DPR 1 CT/CT and 34.05 against 34.14 at DPR 2), so it stays on its
  branch.
- Keeping the cached `ImageData` view. Rejected because a cached view over wasm
  memory detaches at a memory growth, which is the defect `4717f9a1` was
  reverted for.
- A GPU stack drawing path. Rejected because it is blocked by the render
  module's size budget and is a new story, not a promotion.

## Dependencies, write ownership and resources

Declared dependencies: F-322 (done) for the tree this promotion starts from,
F-323 and F-324 (done) for the relabel guard and the re-cache carry the base
already holds, F-301 and F-300 for the packaged stack view and the worker route,
F-247 and F-300 for the mask and table charges the compact entry carries, and
F-231 for `CommittedFrame`.

Source-level dependencies and safe order:

1. F-323 and F-324 are already merged on the base at `c0b6c3a7` and `5b0ca350`.
   The port keeps their guard and carry, and every later session change sits on
   them.
2. Areas A, B and C merge together, because they share `cpu.rs` and the raster
   tests. One writer owns `crates/ocelli-render/src/cpu.rs` for the whole story.
3. Areas D and E merge together, because `session.rs`, `image.rs` and `bulk.ts`
   are shared and the u16 cold commit depends on the compact store. One writer
   owns `crates/ocelli-wasm/src/session.rs` and `crates/ocelli-cache/src/image.rs`.
4. Area F merges after E, because `remote.rs` carries both the staging path and
   the u16 wire. One writer owns `crates/ocelli-wasm/src/remote.rs`.
5. Areas H, I and J merge last. Area H touches `canvas.rs` and the browser
   suites, area I touches the pool and the React binding, area J touches
   `Cargo.toml` and the bench runner.
6. The comment relabel and the LLD corrections come after the code is green.

Files that cannot have concurrent writers: `crates/ocelli-render/src/cpu.rs`,
`crates/ocelli-wasm/src/session.rs`, `crates/ocelli-wasm/src/remote.rs`,
`crates/ocelli-cache/src/image.rs`, `packages/core/src/bulk.ts`,
`packages/core/src/stack-render.worker.ts` and
`packages/core/src/stack-decode.worker.ts`. The ledgers
(`docs/sprints/*`, `docs/hld/DEVIATIONS.md`) are one writer, the lead.

Resources: no GPU is needed for the code change. A GPU is needed for the
oracle row and for the matched batch, and a headed Chrome is needed for
`cpu-canvas.mjs` and `stack.mjs`. Those run serially and one at a time, on the
equipped Linux host. No `unsafe`, no pixel across the main-thread boundary and
no new dependency beyond `bytemuck` on `ocelli-core`, which the workspace
already pins, and `sha2` as a dev-dependency of `ocelli-wasm`.

## Verification and evidence reuse

Focused checks, each read from its own exit code and never from a pipe tail:

```bash
bin/ocelli.sh fmt
bin/ocelli.sh check ocelli-core
bin/ocelli.sh check ocelli-cache
bin/ocelli.sh check ocelli-pixel
bin/ocelli.sh check ocelli-render
bin/ocelli.sh check ocelli-viewport
bin/ocelli.sh check ocelli-wasm
bin/ocelli.sh test ocelli-cache
bin/ocelli.sh test ocelli-pixel
bin/ocelli.sh test ocelli-render
bin/ocelli.sh test ocelli-wasm
bin/ocelli.sh clippy ocelli-core
bin/ocelli.sh clippy ocelli-cache
bin/ocelli.sh clippy ocelli-pixel
bin/ocelli.sh clippy ocelli-render
bin/ocelli.sh clippy ocelli-viewport
bin/ocelli.sh clippy ocelli-wasm
```

The exhaustive interpolation test is ignored by default and must be run
explicitly:

```bash
bin/ocelli.sh test ocelli-render floor_fraction_agrees_on_every_f32_pattern -- --ignored
```

The wasm size check:

```bash
python3 scripts/pin_and_size_check.py --with-size
```

The TypeScript and browser checks:

```bash
npm run lint
npm run typecheck
npm run test
node packages/core/cpu-canvas.mjs
node packages/core/browser/stack.mjs
node packages/core/browser/stack.mjs --dpr
node packages/core/browser/stack.mjs --dpr-change
node packages/core/browser/stack.mjs --session-clear
node packages/core/browser/stack.mjs --cine
node packages/core/browser/stack.mjs --memory
node packages/core/browser/stack.mjs --overlay
node packages/core/browser/stack.mjs --overlay-skew
node packages/core/browser/stack.mjs --release
node packages/core/browser/stack.mjs --part10-url
```

The oracle comparison, on the equipped host:

```bash
bin/ocelli.sh oracle
```

The matched batch, with the environment from
`docs/sprints/CURRENT_SPRINT.md` and the commands at
`docs/lld/benchmarks.md:466-471`:

```bash
node tools/bench/src/stack_trial.mjs --app ../dicom-tools-s53-trial --out <ignored-dir> \
  --candidate <built app_dist> --baseline <pre-change dir> --matched
node tools/bench/src/stack_trial.mjs --app ../dicom-tools-s53-trial --out <ignored-dir> \
  --candidate <built app_dist> --baseline <pre-change dir>
```

The final profile is the sprint's gate set, run after the tree is staged, as
`AGENTS.md` requires. The evidence this plan reuses: the F-322 sprint's 37
gates, 74 judged views and its corpus pass on `f17632c3fff4`, and the F-322
matched batches `target/f322/same6` and `native6`. What invalidates that
evidence is a changed source tree, a changed reference, a changed tolerance, a
changed browser, a changed Chrome version, or a different host. The promoted
tree is a new source identity, so the F-322 gate evidence is a baseline, not a
pass for this story. Every observation must be re-run on the promoted artifact.

Performance acceptance needs the workload, the release build and the threshold.
The workload is two 512 CSS pixel square views at DPR 2 (and DPR 1 for the
matched run), two decode workers for Ocelli, 100 synthetic 512 square CT and 128
square PT frames, CT/CT and CT/PT. The thresholds are F-322's, median fps at
least 29.5 and median p95 at most 33.4 ms per view, from
`tools/bench/src/stack_trial.mjs:34-35`. The CPU ms per image is a new row and
has no threshold of its own, and the 2026-12-16 batch records the incumbent
row beside it. A missing observation does not become a passed row.

For the CPU-cost measurement, the collector is `stack_trial.mjs`: it samples
each product process's `cpuTime` and `rssKiB` before and after a run
(`stack_trial.mjs:248-252`), and it records per-view `rows` with `fps`, `p50`,
`p95`, `stepP50` and `stepP95` (`:31-35`). CPU ms per image is the process
CPU-time delta over the displayed frame count for the scored window. The clock
is the host's process CPU time, not wall time. The browser and worker overhead
are inside the renderer process's CPU time. A changed process set or a
non-integer reading refuses the observation. The runner keeps the rows a failed
cine check judged (`7b891e61`), so a failure can be read afterwards and still
fails the run.

## Boundary and tier

- wasm-bindgen: `ocelli-wasm` only, through the existing exports and the four
  new ones (`commit_cached_frame_u16`, `cache_frame_u16`, `sample_u16_ptr`,
  `sample_bytes_u16`).
- Pixels across the boundary: no new route. The decode-to-render frame wire
  already carried samples worker to worker, and the u16 form is the same wire
  with two bytes per sample, copied into the render module's linear memory
  before any draw. It never reaches the main thread and no pixel is drawn from
  a JS pixel object.
- Render-loop allocation: none in pixel storage. The presented bytes are the
  session's pre-sized buffer, sized at bind or resize. The present path builds
  one transient `Uint8ClampedArray` view and one `ImageData` wrapper per
  presented frame and keeps neither, recorded as deviation D-40: it allocates a
  JS wrapper object, never pixel storage. The preset table, the corner memo and
  the geometry are reserved on first use inside a draw and reused after,
  recorded as deviation D-41.
- unsafe: none. `bytemuck::cast_slice` and `bytemuck::NoUninit` are safe
  (`crates/ocelli-core/src/value.rs:16`, `:26-30`), and no new `unsafe` appears
  in the diff (`git diff d84e93ab exp/f322-final-a | grep -E '^\+.*\bunsafe\b'`
  finds only two comment lines that describe why a safe route was chosen).
- Tier A (WebGPU): degraded to the CPU raster. The packaged stack view draws
  every frame through the tier C CPU raster on every tier under D-36
  (`packages/core/src/stack-render.worker.ts:7`,
  `docs/lld/public-api.md:805-807`), so tier A receives this CPU improvement and
  no GPU stack drawing. No GPU claim is made.
- Tier B (WebGL2): degraded to the CPU raster, for the same reason and with the
  same answer. The raster's linear mode stays available, and a tier that cannot
  offer linear refuses it rather than drawing nearest
  (`docs/lld/render-graph.md:701-707`).
- Tier C (CPU): full. The session and the CPU raster are the only consumers of
  this change, and every tier row above is the same code path.

## Tests

| Category | What it proves | Where |
|----------|----------------|-------|
| fixture and exhaustive | The cached table and geometry write the bytes a fresh raster writes, and every input that changes them is not served from the cache. PS3.3 C.11.2.1.2 and C.11.2.1.3.2, HLD 18.2 and 18.3. | `crates/ocelli-render/tests/cpu_cache_identity.rs` |
| exhaustive | `floor_fraction` agrees with the search on every f32 bit pattern for all 13 limits. PS3.3 C.11.3.1.2 linear blending. | `crates/ocelli-render/src/interpolation.rs`, `floor_fraction_agrees_on_every_f32_pattern` |
| exhaustive | Every 16-bit container and shape unpacks to the same stored value. PS3.3 C.7.6.3, Bits Stored and Pixel Representation. | `crates/ocelli-pixel/src/stored_pixel.rs` |
| exhaustive and random | The histogram auto window equals the pool. PS3.3 C.11.2.1.3.2. | `crates/ocelli-pixel/tests/auto_window_histogram.rs` |
| fixture and random | The percentile window over the stage one samples equals the frame route bit for bit. PS3.3 C.11.1. | `crates/ocelli-pixel/tests/percentile_window_samples.rs` |
| fixture | The cold u16 commit draws every f32 commit byte, and the resident show draws the restore's bytes. PS3.3 C.7.6.3 and C.11.2. | `crates/ocelli-wasm/src/session.rs`, `mod tests` |
| fixture | A same-content same-extent `cache_frame_u16` keeps the resident frame's mask and VOI LUT item, so F-324's re-cache carry reaches the u16 arm. PS3.3 C.9.2 and C.11.2. | `crates/ocelli-wasm/src/session.rs`, `cache_frame_u16_keeps_the_resident_frames_mask_on_a_same_content_recache` and `cache_frame_u16_keeps_the_resident_frames_voi_lut_on_a_same_content_recache` |
| fixture | The staged identity wire is the triple joined by a backslash, and the direct-copy staging path is the word round trip. PS3.5 6.2 and 9.1. | `crates/ocelli-wasm/src/decode_support.rs`, `remote.rs` |
| digest | The decoded samples match a recorded SHA-256, so a changed byte fails by name. PS3.3 C.7.6.3. | `crates/ocelli-wasm/tests/decode_equiv.rs` |
| unit | The u16 wire's length and format are refused when they disagree, and the sink refuses a u16 wire without the u16 export. | `packages/core/src/bulk.test.ts`, `stack-render.worker.test.ts`, `stack-decode.worker.test.ts` |
| unit | The React key cache forwards a mutated entry and does not serialise an index-only re-render. | `packages/react/src/OcelliStackView.test.tsx` |
| unit | The decode pool warms once, starts lazily, and refuses a failed construction or connection without dispatching. | `packages/core/src/stack-workers.test.ts` |
| browser | The CPU canvas presents the drawn bytes and its counts follow the fresh-view design. | `packages/core/cpu-canvas.mjs` |
| browser | All ten stack modes pass, including the cine rate and the memory bound. | `packages/core/browser/stack.mjs` |
| browser | The wasm boundary suite passes at the generated offsets and ring stride. | `packages/core/src/boundary.wasm.test.ts` |
| external | The oracle comparison is unchanged at 74 judged views. | `bin/ocelli.sh oracle` |
| external | The matched trial batch records CPU ms per image, p95 and fps for CT/CT and CT/PT at DPR 1 and 2. Recorded on 2026-12-16. | `tools/bench/src/stack_trial.mjs` |

The fixture rows cite their DICOM section because every one of them asserts a
pixel byte. The timing tests in `cpu_linear_timing.rs` and `cpu_preset_timing.rs`
are instruments and are not acceptance evidence on their own.

## Parity surface covered

`docs/hld/B-parity-surface.md:24`, Viewport types, the STACK row only. This
story establishes no new observation. The STACK observations F-322 established
remain exactly as they were, because the drawn bytes are identical, and no GPU
throughput, interpolation parity or colour claim is added. The oracle row
(AC21) is a regression check on the existing surface, not a new row.

## Deviations

D-40 records the per-frame transient `ImageData` view over wasm memory in the
CPU canvas present path, against section 26's "No allocation in the render
loop." (`docs/hld/23-performance-rules.md:20`). It allocates a JS wrapper
object, never pixel storage, because a view held from bind detaches when wasm
memory grows. D-41 records the one-time first-use reservations inside a draw,
the preset table, the linear corner memo and the geometry, against section
17's and section 26's "No allocation in the render loop.". Each is reserved
inside the first draw that reads it and grows only for a larger extent, so
steady playback allocates nothing, and pre-sizing would hold the 768 KiB
table in a colour-only view. D-07, D-11, D-36 and D-39 apply
and are unchanged. Onepost is out,
so `docs/hld/21-worker-protocol.md:24` is unchanged and needs no row.

## LLD impact

`/complete-feature` updates these files, and `/implement-feature` section 7
updates none of them because they are not user-facing.

- `docs/lld/render-graph.md:708-715` must replace the 16 KiB per-draw table with
  the per-raster 98,304-entry table keyed by `TableIdentity`, the geometry keyed
  by `GeometryKey`, the linear footprints and the corner memo keyed by the full
  texel index. It must state that a presentation change invalidates the table in
  O(1) and that a draw reuses the memo only within itself.
- `docs/lld/pixel-pipeline.md:279-291` must add the histogram route to the
  automatic window, with its fast-subset condition and its fallback to the pool.
- `docs/lld/pixel-pipeline.md:354-390` must add
  `positive_percentile_window_samples` beside the frame route, with the same
  rank, stride and refusal rules.
- `docs/lld/cache.md:529-534` must say `CommittedFrame` carries the samples, the
  mask and the table, that the samples are a `CompactSamples` handle, that a
  u16 frame holds one word per sample, and that the charge is the sample bytes
  plus the mask and table charges.
- `docs/lld/cache.md:540-546` must name `cache_frame` and `cache_frame_u16`
  beside `commit_cached_frame` as fillers of the cache.
- `docs/lld/cache.md:548-558` must say a resident show adopts the entry's shared
  sample handle rather than copying, and that the displayed handle owns its
  samples across an eviction.
- `docs/lld/viewport.md:661-680` must say the present path builds one transient
  `ImageData` per presented frame and retains none, and that the readback and
  refit rules are unchanged.
- `docs/lld/public-api.md:805-807` and `:1018-1020` keep their tier statement
  and their drain-once sentence in the base promotion. The drain sentence
  changes only if onepost is taken.
- `docs/lld/public-api.md` and `docs/lld/typescript-packaging.md:210` must add
  the u16 frame wire, `SampleFormat`, the optional `commitAllocatedU16` sink
  method and the four new wasm exports.
- `docs/lld/public-api.md:708-800` must add the lazy slot start and the one
  first-show warm message to the stack decode pool.
- `docs/lld/typescript-packaging.md` must add `SampleFormat` to the exported
  types and `OcelliStackView`'s key cache to the React binding description.
- `docs/lld/build-targets.md:572-591` and `:835` must record the per-package
  `opt-level` entries and state that both size records are unchanged.
- `docs/lld/feature-availability.md:35` must extend the `CpuRaster` row with the
  cached table, the geometry and linear caches, and the measured CPU cost.
- `docs/lld/benchmarks.md` must record the promoted tree's matched batch and the
  harness change that keeps the rows a failed cine check judged.
- `docs/lld/README.md` needs no new row. `docs/lld/migration.md` needs no change,
  because the legacy pump's drain is not the stack worker's.

## User-facing documentation impact

The grep over the three named files:

```bash
grep -rn "CPU\|cine\|performance\|fps\|frame rate" README.md \
  examples/folder-viewer/src/use.html examples/folder-viewer/src/more.html
```

- `README.md:153-158` carries the cine claim: "On one Linux workstation the
  packaged viewer sustained 29.9 to 30 fps per view on synthetic CT/CT and CT/PT
  stacks at DPR 2", with a link to `docs/lld/benchmarks.md#s531-measurements`.
  That figure belongs to the S53.1 artifact. The promoted tree's 2026-12-16
  matched batch is now recorded, so the sentence points at that batch's dated
  section and carries its CPU ms per image with the batch cited as the source.
- `examples/folder-viewer/src/use.html:571` says the stack view draws every frame
  on the CPU. That is still true and needs no change.
- `examples/folder-viewer/src/use.html:1011` and `:1035` describe tier C and
  `CpuRaster`. They are still true and need no change.
- `examples/folder-viewer/src/more.html:143` says an unavailable tier is named
  and that a checked API is not a performance claim. That is still true and
  needs no change.
- `examples/folder-viewer/src/more.html:323` says Nearest and Linear were
  observed on CPU. That is still true and needs no change.

So the user-facing changes are the README's fps sentence, which names the
2026-12-16 batch it was observed on, and the Use book's `auto_window` sentence
(`examples/folder-viewer/src/use.html:797`), which now names the histogram
route.

## Resolved decisions

- **ID and sprint allocation.** F-325, epic E17.19, sprint S53.1, recorded in
  `docs/sprints/BACKLOG.md`, `docs/sprints/allocation.json`,
  `docs/sprints/CURRENT_SPRINT.md`, `docs/sprints/SPRINT_PLAN.md` and
  `docs/sprints/SPRINT_TRACKER.md`.
- **Estimate.** 2w.
- **onepost in or out.** Out. The 2026-12-16 matched batch measured final-b
  (onepost) at 28.00 against final-a's 27.77 ms per image at DPR 1 CT/CT and
  34.05 against 34.14 at DPR 2, within noise, so it stays on its branch and AC29
  is resolved as out.
- **The transient `ImageData` wrapper against section 26.** Recorded as
  deviation D-40, affected AC AC18. It allocates a JS wrapper object, never pixel
  storage, because a view held from bind detaches when wasm memory grows.
- **The first-use cache reservations against sections 17 and 26.** Recorded as
  deviation D-41, approved by the operator on 2026-12-16. Pre-sizing would hold
  the 768 KiB table in a colour-only view.
- **The comment relabel.** Every `F-322`, `F-323`, `F-324` and `F-325` tag in the
  lines this story adds that names an experiment area becomes `F-325`, except the
  references to the real F-324 re-cache carry, which keep their tag. The census
  over `git diff 5b0ca350 -- crates packages tools scripts`, added lines only,
  moves from 53 `F-322`, 20 `F-323`, 18 `F-324` and 21 `F-325` to 0 `F-322`,
  0 `F-323`, 3 `F-324` and 109 `F-325`, counted before the review
  remediation added further `F-325`-tagged test comments. Every added tag
  names F-325 or the real F-324 carry. Affected AC: AC27.
- **LLD correction ownership.** This story corrects the stale lines at
  completion, as listed under LLD impact.
- **The matched batch host.** AC24 is recorded by the 2026-12-16 batch on the
  equipped Linux host, headed Chrome 159.0.8154.58, the pinned trial at
  `966ff9d8`, with the CPU ms per image, RSS, p95, step and fps rows in the
  F-322 progress note section "2026-12-16 13:46".
