# F-302, Single-frame eviction exported, and cache purge documented

**Status**: approved
**Epic ref**: E17.9
**Sprint**: S52
**Estimate**: 1.5 to 2 d, provisional (backlog 1w, earlier draft R4 1 to 1.5 d)
**Implementer**: a Claude agent for every slice. Every change is reviewed by a separate Claude agent who is not its author (operator, 2026-12-08, S52 design round, no GLM).

Every Ocelli `file:line` below was re-read on `sprint/s52` at `7b70c908`. Target paths are under `/data/projects/dicom-tools/frontend/src` on `feature/operator-workspace` at `a885d19a`, read only.

## Normative source, transcribed

### HLD section 20 as built, `docs/lld/public-api.md` "Session frame cache"

> "`releaseSeries(wasm, series)` returns the frames released. `releaseStudy(wasm, series)` takes the caller's list of series, validates every entry before the first call, skips duplicates and sums the counts, one export call per series, because the cache holds no study."

> "A non-`u32` index, epoch, column, row or budget and a `bigint` outside `u64` are `InvalidValue`, and an unknown request key is `UnknownOption`, each before any export call."

### The cache, `crates/ocelli-cache/src/image.rs`

`:61-69`, the key:

```rust
pub struct FrameKey {
    pub series: SeriesId,
    pub instance: u32,
    pub frame: u32,
}
```

`:814-817`:

```rust
/// Explicitly release a frame. Not an eviction, and emits no event.
pub fn remove(&mut self, key: &FrameKey) -> Option<V> {
    self.decoded.remove(key).map(|held| held.value)
}
```

`:786-805`, `release_series`: "One `Released` event, or none when nothing was held."

### The session, `crates/ocelli-wasm/src/session.rs:821-836`

> "Release every cached frame of `series` and push the release event. The displayed frame is outside the cache and stays."

It calls `self.emit(&events)` and then `self.emit_band()`, and `emit_band` (`:888-896`) pushes a pressure reading only when the band changed.

### The stack key wire, `docs/lld/public-api.md` "Minimal resident stack initialization"

> "Each record is little-endian u64 series, u32 instance and u32 frame."

### The epoch rule, same section

> "Only the selected index in the installed epoch can commit. ... A refused stale frame does not become the neighbour's pixels."

### The incumbent, `viewer/cornerstone.ts`

- `:139-155`, `purgeImageCaches`: bumps `purgeEpoch`, calls `imageCache.purgeCache()` and `wadouri.dataSetCacheManager.purge()`.
- `:163-175`, `dropImage(imageId)`: `imageCache.removeImageLoadObject(imageId)` and `dataSetCacheManager.unload(fileUri(imageId))`.
- `:180-196`, `loadImage`: `dropImage` runs **only** when a load lands after a purge (`if (epoch !== purgeEpoch) dropImage(imageId)`).
- Callers of the purge: `enterStudy` (`:203-207`), `forgetStudy` (`:209-212`), `reloadImages` (`:221-225`), `session/SessionProvider.tsx:130` on `pagehide`, and `session/clear.ts:74` through `forgetStudy` on sign-out, 401, permission change and other-tab clear.

## What the specification does not cover

1. **Whether releasing the frame on screen blanks it.** `release_series` keeps the display. This plan applies the same rule to one frame, so a release is never a blank. Blanking is F-301's `clear()`.
2. **The event.** `ImageCache::remove` emits nothing. A one-frame release pushes a band update only, through `emit_band` (INDEX routine 23).
3. **The target's real use of single-frame eviction.** The target calls `removeImageLoadObject` only from `dropImage`, and only for a load that lands after a purge. Ocelli refuses that load before it enters the cache, by the epoch rule above, once F-301's `setStack` or `clear` installs a new epoch. So the port needs no one-frame call. The export is kept because the operator's goal is at least what cornerstone does, and cornerstone-core 2.6.1 exposes `removeImageLoadObject` to any app. It is small.
4. **Purge across several views without a singleton.** Each F-301 view's render worker holds its own cache. The library keeps no registry of views (`docs/lld/public-api.md` "React binding": "There is no context and no module singleton"). The app keeps its own set, as the target already does with `onClear` (`session/clear.ts:21-27`), and calls `release()` on each. Routine, stated here.
5. **The raw-file cache.** There is none. A decode worker holds one staged body (`release_body`, `crates/ocelli-wasm/src/remote.rs:968`, export `:2444`). `dataSetCacheManager.purge()` maps to the pool's `releaseBodies()` below, so no encoded body of the previous study stays in a decode worker after a study change.

## Problem and reproducer

The incumbent evicts one image with `removeImageLoadObject(imageId)`. `@ocelli/core` frees a series or a list of series (`packages/core/src/frame-cache.ts:149`, `:159`) and has no one-frame call. `ImageCache::remove` exists in Rust (`image.rs:815`) and is used inside the session only to re-key an entry (`session.rs:678`), with no export. Reproducer: `grep -n release_frame crates/ocelli-wasm/src/session.rs packages/core/src/frame-cache.ts` finds nothing. Inventory need 5, mapping row 5.

### What changed since R4

- Line numbers: the `release_series` export moved from `session.rs:2147` to `:2151`. `ImageCache::remove` is still `image.rs:814-817`, `frame-cache.ts` still `:149` and `:159`.
- Nothing of R4 has landed. F-301's `stack-view.ts` does not exist yet, so slice B still waits for it.
- New: the target uses single-frame eviction only for late loads (decision 3), so the export has no target caller. The pool's `releaseBodies()` is added so the purge row for the raw-file cache has a real call (decision 5). R4 said "nothing to do", which left a previous study's encoded body in a decode worker until its next fetch.

## Scope, API and compatibility

### Rust

```rust
// crates/ocelli-wasm/src/session.rs, impl Session, beside release_series (:825)
/// Release one cached frame. The displayed frame stays. Returns 1 when the
/// frame was held and 0 when it was not. Pushes a pressure reading only
/// when the band changed.
pub fn release_frame(&mut self, series: u64, instance: u32, frame: u32) -> u32;

// the export, beside release_series (:2151)
#[wasm_bindgen(js_name = release_frame)]
pub fn release_frame(series: u64, instance: u32, frame: u32) -> u32;
```

### `@ocelli/core`

```ts
// packages/core/src/frame-cache.ts
// FrameCacheExports gains: release_frame(series: bigint, instance: number, frame: number): number
export function releaseFrame(wasm: FrameCacheExports, key: StackFrameKey): boolean;

// packages/core/src/stack-view.ts (F-301's file), slice B
interface StackView {
  releaseFrame(index: number): Promise<boolean>; // the entry at index in the current stack
  release(): Promise<number>;                    // every frame this view's cache holds, display kept
}

// F-300's decode pool, slice B. F-300's openStackDecodePool returns it, one per page,
// shared by every view under D-36
interface StackDecodePool {
  releaseBodies(): Promise<number>;              // staged bodies dropped across the pool
}
```

`releaseFrame` validates `key.series` as a `bigint` in `u64`, and `instance` and `frame` as `u32`, with the file's existing `u64` and `u32` helpers, and throws `InvalidValue` before any export call. An unknown key in `key` is `UnknownOption` through `refuseUnknownOptions` and a new `STACK_FRAME_KEY_KEYS` list in `options.ts`, unless F-230's lists already carry one, which the implementer checks first.

`StackView.releaseFrame(i)` throws `InvalidValue` for an index outside `0..length` and posts one message to its render worker, which calls `releaseFrame` with the key `setStack` installed at `i`, and drops the view's kept facts for `i`. `StackView.release()` calls `releaseSeries` for every series id the view has installed and drops every kept fact, so the next `show` of any index fetches. `releaseBodies()` posts an untagged `release` to each decode worker, which under F-300's port scoping drops the staged body whatever views it served, and sums the `release_body` answers.

Non-goals: a study object in the cache, a library-wide purge.

Compatibility: additive. The render module's export tuple grows by one name.

### The purge pattern, for `docs/lld/public-api.md` and F-306

| Incumbent | Ocelli |
|-----------|--------|
| `imageCache.purgeCache()` on study change | `view.release()` on each view the app holds, then `view.setStack(newEntries)` |
| `dataSetCacheManager.purge()` | `pool.releaseBodies()` |
| purge on sign-out, 401, permission change, other-tab clear | `view.destroy()` from each view's `onClear` handler, then `pool.close()` |
| a load landing after a purge is dropped (`purgeEpoch`) | `setStack` and `clear` install a new epoch, and the session refuses an older epoch's frame before it is cached, so the app needs no epoch of its own |
| `removeImageLoadObject(imageId)` | `view.releaseFrame(index)` |
| `dataSetCacheManager.unload(uri)` | nothing per file: a decode worker holds one staged body, replaced on its next fetch and dropped by `releaseBodies()` |

## Consumer and provider map

| Consumer / entry point | Concrete provider | Caller context / policy | Observable output |
|------------------------|-------------------|-------------------------|-------------------|
| `StackView.releaseFrame` | render worker message, then `releaseFrame` | current stack only | boolean, next `show` fetches |
| `StackView.release` | `releaseSeries` per installed series | display kept | frame count |
| `releaseFrame` | `release_frame` export | validate first | 1 or 0 |
| `Session::release_frame` | `ImageCache::remove`, `emit_band` | display kept | `cache.pressure` only on a band change |
| `StackDecodePool.releaseBodies` | `release_body` in each decode worker | no view scoping, it is the page-level purge | count |
| folder viewer (unchanged) | does not call it | | unchanged |

## State transitions and invariants

| Entry point / starting state | Input or event | Resulting state and output | Refusal and preserved state |
|------------------------------|----------------|----------------------------|-----------------------------|
| frame k cached, not shown | `release_frame(k)` | 1, `frame_resident` false for k | others of the series stay |
| frame k cached and shown | `release_frame(k)` | 1, the bitmap stays, a resize redraws it from the committed samples | committed samples untouched |
| frame k not cached | `release_frame(k)` | 0 | nothing changes, no ring entry |
| any | the same call twice | 1 then 0 | the second is a true no-op |
| view with kept facts | `releaseFrame(i)` | next `show(i)` fetches | other indices stay kept |
| view | `release()` | every next `show` fetches, display kept | |
| a release in flight | `setStack` | the release resolves against the old keys | the new stack's facts are not touched |

## Ownership, commit and recovery

Not a new resource. The cache entry's owner is the session, and a release is idempotent by its return value. `releaseFrame` refuses before any export call, so a refused key changes nothing.

## Numbered acceptance inventory

| ID | Trigger and expected behavior | Test / observation | Wrong implementation rejected | Evidence stage / owner |
|----|-------------------------------|--------------------|-------------------------------|------------------------|
| AC1 | Three 1,048,576-byte frames cached in series 5, instances 0 to 2. `release_frame(5, 1, 0)` returns 1, instances 0 and 2 stay resident, a second call returns 0 | `session.rs` tests beside `release_series_reports_one_event_and_keeps_the_display` (`:3841`) | releasing the whole series, returning 1 twice | implementation, Claude |
| AC2 | Releasing the frame on screen returns 1, the committed samples are unchanged, and a following `resizeCpuCanvas` to a new extent republishes the same frame | same | a release that blanks or frees the committed samples | implementation |
| AC3 | The cache's `used` drops by exactly 1,048,576, read from `frame_cache_pressure` before and after. A release that crosses a band pushes exactly one pressure reading and no `cache.released` entry. One that does not cross pushes nothing | same, draining the ring | a budget left charged, a `Released` event for one frame | implementation |
| AC4 | `releaseFrame` with `series: -1n`, `2n ** 64n`, a number series, `instance: 1.5`, `frame: -1` or `frame: 2 ** 32` throws `InvalidValue`, an extra key throws `UnknownOption`, each with no export call | `packages/core/src/frame-cache.test.ts`, a recording fake | a truncated number reaching wasm | implementation |
| AC5 | `StackView.releaseFrame(i)` makes the next `show(i)` fetch and leaves `show(j)` resident. `release()` makes every next `show` fetch while the bitmap stays. An index of `length` throws `InvalidValue` | `packages/core/src/stack-view.test.ts` | kept facts that skip the fetch after a release | implementation, after F-301 |
| AC6 | `releaseBodies()` on a pool of two decode workers, one with a body staged for two views' ports, resolves 1, and a second call resolves 0 | `stack-workers` test with mocked glue | a pool method that reports success without calling `release_body`, an untagged release that keeps a body because another port is recorded | implementation, after F-300 |
| AC7 | The purge table above has a row for every cache call in the target's `viewer/cornerstone.ts` (`purgeCache`, `removeImageLoadObject`, `dataSetCacheManager.purge`, `.unload`) | F-306's census row | a missing row | integration, F-306 |
| AC8 | The render module stays inside `ci/wasm-size-budget.json`, and the export tuple in `scripts/pin_and_size_check.py` grows by exactly `release_frame`. If the module grows past its budget the implementer stops and reports to the lead, and no budget file is re-baselined | `bin/ocelli.sh wasm`, `pins` gate | an unmeasured size claim, a budget raised to fit | integration |

## Approach

- **Slice A, no dependency (Claude).** `Session::release_frame` and its export (AC1 to AC3), then `releaseFrame` in `frame-cache.ts` (AC4). The pin tuple and the size measurement (AC8) land after F-300's `pin_and_size_check.py` edit, by the lead's order for that file.
- **Slice B, after F-300, F-301 and F-305 (Claude).** `StackView.releaseFrame` and `release()` in F-301's file and its render worker message (AC5), `releaseBodies()` on F-300's pool (AC6), and the purge section in `docs/lld/public-api.md`.

Rejected: a `Released` ring event for one frame, which counts the caller's own act (routine 23). A library registry of views for a page-wide purge, which would be the module singleton the React binding rules out.

## Dependencies, write ownership and resources

- Declared: none. Source-level: slice B needs F-301's `stack-view.ts` and render worker additions and F-300's pool.
- Writes: `crates/ocelli-wasm/src/session.rs`, `packages/core/src/frame-cache.ts` and test, `packages/core/src/options.ts` (if a key list is needed), `packages/core/src/index.ts`, `scripts/pin_and_size_check.py`, then `packages/core/src/stack-view.ts` and test, `packages/core/src/stack-render.worker.ts`, F-300's pool file, `docs/lld/cache.md`, `docs/lld/public-api.md`, `README.md`.
- Safe order, the lead's: slice A's `session.rs` and `frame-cache.ts` work first, before F-300 starts its `session.rs` slice, because `session.rs` has one writer at a time (F-302 slice A, then F-300, then F-301). `scripts/pin_and_size_check.py` is written by F-299, then F-300, then the others, so slice A's pin tuple edit waits for F-300's. `stack-view.ts` is created by F-301 and then written by F-305 and then by this story's slice B. `stack-render.worker.ts` and `stack.mjs` are F-300's, then F-301's, then slice B's and F-305's, never concurrently.
- No GPU, browser or corpus resource.

## Verification and evidence reuse

`bin/ocelli.sh check ocelli-wasm`, `bin/ocelli.sh test ocelli-wasm`, `npx vitest run packages/core/src/frame-cache.test.ts packages/core/src/stack-view.test.ts`, `npm run typecheck`, `bin/ocelli.sh wasm`, `bin/ocelli.sh gate pins`, `bin/ocelli.sh gate --floor`. Mutations: remove the whole series (AC1 red), skip `emit_band` (AC3 red on the crossing case), cast a bigint to a number before validation (AC4 red), keep the facts after a release (AC5 red). Evidence is invalidated by any change to `session.rs`, `frame-cache.ts` or the view's release path.

Development verification runs on Linux. In `gate corpus` the seven lossy decode-digest rows `syntax/j2k_lossy.dcm`, `j2k_lossy_empty_bot.dcm`, `htj2k_lossy.dcm`, `htj2k_lossy_empty_bot.dcm`, `jpegxl_lossy.dcm`, `jpegxl_lossy_empty_bot.dcm` and `jpegxl_xyb_rgb8.dcm` are named in this story's evidence as a known Linux environment difference and never recorded as a Linux pass. Any other corpus failure blocks.

## Boundary and tier

- wasm-bindgen: `ocelli-wasm` only (`release_frame`)
- Pixels across the boundary: no
- Render-loop allocation: none, `ImageCache::remove` frees and allocates nothing
- unsafe: none
- Tier A (WebGPU): n/a, cache bookkeeping
- Tier B (WebGL2): n/a, cache bookkeeping
- Tier C (CPU): n/a, cache bookkeeping

## Tests

| Category | What it proves | Where |
|----------|----------------|-------|
| unit | AC1 to AC3 | `crates/ocelli-wasm/src/session.rs` tests |
| unit | AC4 | `packages/core/src/frame-cache.test.ts` |
| unit | AC5 | `packages/core/src/stack-view.test.ts` |
| unit | AC6 | F-300's pool test |
| size | AC8 | `bin/ocelli.sh wasm` |

No pixel arithmetic, so no fixture is required.

## Parity surface covered

None. Appendix B has no cache-control row. The behaviour matches cornerstone-core 2.6.1's `removeImageLoadObject` for the migration.

## Deviations

None.

## LLD impact

`docs/lld/cache.md` (one-frame release), `docs/lld/public-api.md` "Session frame cache" (`releaseFrame`) and a "Purge pattern" paragraph.

## User-facing documentation impact

README: one line in the cache paragraph and the purge table. `use.html` and `more.html`: no change, the folder viewer does not call it.

## Open questions

### Material, new

None open. The operator's 2026-12-08 S52 design round ("Accept all recommendations") settled what this plan depended on: F-300's decode pool is one per page and shared by views under D-36, so `releaseBodies()` is an untagged, page-level release on that pool, and every slice is implemented by a Claude agent and reviewed by a separate Claude agent who is not its author, no GLM. What it changed: the pool comment, `releaseBodies`' release rule, AC6's negative case, and the implementer and order lines.

### Answered, reused

- R4 OQ1, the event for a one-frame release: band update only (INDEX routine 23, operator 2026-12-03).
- Purge across views: the app holds its views, no library registry (decision 4, routine, from the React binding's documented no-singleton rule).
