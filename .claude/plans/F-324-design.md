# F-324, A prefetch of the displayed frame keeps its mask and VOI LUT item

**Status**: approved
**Epic ref**: E17.18
**Sprint**: S53.1
**Estimate**: 1w

Approved by the operator's decision of 2026-12-16 to land the F-322 CPU work and both defects in S53.1.

## Normative source, transcribed

`docs/lld/viewport.md:326-329` (the VOI LUT item's cache entry):

> The render session's `accept_voi_lut` installs a wire only for the displayed commit, by index, epoch and content, keeps the table on that frame's cache entry, reinstalls it on a resident show and drops the installed table at every commit and at a show of a frame without one.

`docs/lld/public-api.md:843-850` (the prefetch):

> `prefetch(indices)` caches frames without drawing them, one at a time on each idle decode worker, below every `show`. A kept index, the shown index and an index already requested for the current stack are skipped, so after `setStack` or `clear` an index the old stack is still fetching is requested again. A prefetched frame never presents, moves the shown index or changes the readback, and its cache entry is subject to `frameBudgetBytes` like any other. An index outside the stack throws `InvalidValue` with nothing posted.

`docs/lld/cache.md:548-558` (residency and the displayed frame):

> **Residency is a query that is not a use.** `is_resident` reads through `Lru::peek`, which moves no tick, and removes nothing on a mismatch. `show_resident` is the use. It refuses any index but the viewport's selected one with the `Selection` refusal and draws nothing, a hit copies the samples into the displayed frame's two buffers and adopts it with generation 0, a mismatch is F-224's stale removal and leaves the display as it was, and a miss changes nothing. **The displayed frame is outside the budget.**

`docs/lld/pixel-pipeline.md:1117` (the mask's place in the draw):

> The mask is not a chain stage. It is applied to the drawn display bytes after the whole chain, stages 1 to 4 and the inversion included, exactly once, and the user's invert toggle never inverts it.

The mask and table cache charge is stated only in code, because `docs/lld/cache.md:529-534` still says the opposite. Transcribed from `crates/ocelli-cache/src/image.rs`:

> `image.rs:404-408`: F-247. A committed frame also carries its presentation mask when the session accepted one for it, PS3.3 C.9.2 and C.7.6.11. The mask is part of the cached value: a resident hit restores it with the samples, and [`Budgeted::bytes`] charges it, so the budget sees the mask's own bytes beside the samples it belongs to.

> `image.rs:418-422`: F-300. The frame's own VOI LUT Sequence item, PS3.3 C.11.2, when the session accepted one for it, held by reference count with the session. A table belongs to its frame, so a resident show restores this one and a frame without one draws through its window.

> `image.rs:513-529`: the charge is the sample count times `size_of::<Stored>()`, plus the mask's `heap_bytes()` and `size_of::<PresentationMask>()` and `2 * size_of::<usize>()`, plus the table's `entry_count() * 2 * size_of::<f32>()` and `size_of::<LutDescriptor>()` and `2 * size_of::<usize>()`, each saturating.

From `crates/ocelli-wasm/src/session.rs`:

> `session.rs:736-741`: The accepted mask charges the cached entry beside its samples: the matching cached frame is removed, carries the mask and reinserts under the same key, emitting the ordinary admission events.

> `session.rs:928-931`: Keep `lut` on the cache entry of the displayed frame at `index`, F-300, the F-247 mask's remove, attach and reinsert, so the budget charges the table beside the samples it belongs to.

> `session.rs:1074-1082`: The shown frame's cached mask restores without decode, after the previous frame's mask cleared, so a resident unmasked frame never shows the previous frame's mask. An absent kept mask draws unmasked.

`docs/hld/17-cache-and-allocation.md:20-29` gives only the `Budgeted` trait and `Lru::insert` returning the evicted entries. It has no statement about the mask or table charge.

PS3.3 C.9.2 and C.7.6.11 define the overlay plane and display shutter values the mask carries. PS3.3 C.11.2 defines the VOI LUT Sequence item.

Unless a sentence says otherwise, every source line citation in this plan, in `crates/ocelli-wasm/src/session.rs`, `packages/core/src/stack-render.worker.ts` and elsewhere, is a `ffe97ca9` pre-change line number. The post-change numbers below are on the integrated tree. The worker's comment edits move its constructs down by two to four lines, so `cache_frame` is at `824`, `cacheFrame` at `793-842` and `show_resident` at `909`. After this change lands the accept doc quoted above is at `760-769`, `keep_voi_lut` at `985`, the show restore at `1153-1156` and `Session::cache_frame` at `448-520`.

## What the specification does not cover

- No HLD or LLD sentence states what a re-cache of the same content id and extent must do with the resident entry's mask and table. The code's own docs say the presentation state is part of the cached value and is charged, but the LLD does not repeat that rule, so a re-cache's behaviour is unspecified.
- `docs/lld/cache.md:529-534` says `CommittedFrame` is "columns, rows and the `Stored` samples, and nothing else", which has been false since F-247 and F-300 added the mask and the table. The mask and table charge formulas exist only in `crates/ocelli-cache/src/image.rs`.
- `docs/lld/cache.md:540` says "Only `commit_cached_frame` fills it", which has been false since F-301 added `cache_frame`.
- The LLD does not say whether a prefetch may displace a resident entry that carries presentation state, and it does not say what the documented no-op accept does when the entry lost that state.
- The LLD does not state the recency and `Displaced` event semantics of a same-content prefetch.

## Problem and reproducer

The session-level defect, in `crates/ocelli-wasm/src/session.rs` terms:

1. `commit_cached_frame(ticket, len, meta, 0, epoch, content)` commits a 2 by 2 frame of stored 40 at index 0 and caches it. The entry costs 16 bytes.
2. `cache_frame(ticket, len, meta, 1, epoch, neighbour)` prefetches a second 2 by 2 frame of stored 40 at index 1, the control neighbour. It is resident and costs 16 bytes, so `frame_cache_pressure().used` is 32.
3. `accept_presentation_mask(ticket, len, true, 0, epoch, content)` accepts the overlay mask with P-Value `0xFFFF` for index 0. The entry is removed, carries the mask and reinserts. `frame_cache_pressure().used` is 121, which is 32 bytes of samples plus a mask charge of 89 (`heap_bytes` 1, `size_of::<PresentationMask>()` 72, two `Rc` counters 16). The drawn bytes are `[255, 128, 128, 128]` under the Grey preset at centre 40 width 400.
4. `cache_frame(ticket, len, meta, 0, epoch, content)` prefetches the same content id at the same 2 by 2 extent and the same stack index 0. `cache_frame` builds `CommittedFrame::new` (`session.rs:490`), whose mask and table are `None` (`image.rs:430-438`), and inserts it over the resident entry. The insert displaces the masked entry and emits `Displaced` (`image.rs:774-782`). The entry is now maskless and `used` drops to 32, the two plain entries.
5. A repeated identical `accept_presentation_mask` returns at `session.rs:803-807` because `self.mask` still holds the mask and the flag is unchanged. It never reaches the cache arm at `session.rs:817-825`, so the entry stays maskless.
6. `show_resident(0, epoch, content, 2, 2)` hits the maskless entry and restores its `None` mask at `session.rs:1084-1092`. The next `draw_committed_mono` writes `[128, 128, 128, 128]`, the windowed bytes, instead of `[255, 128, 128, 128]`.

The VOI LUT route is the same shape, on one frame with no neighbour. After `accept_voi_lut` installs a two-entry 8-bit table first mapped at 40 with entries 10 and 20, the frame draws `[10, 10, 20, 10]` and the entry costs 112, which is 16 bytes plus a table charge of 96 (`size_of::<LutDescriptor>()` 64, two `Rc` counters 16 and the two entries' `f32` tables 16). A same-content same-extent `cache_frame` drops the table charge to 16. A repeated identical `accept_voi_lut` returns at `session.rs:893` before `keep_voi_lut`, and `show_resident` drops the installed table through `show_voi_lut(None)` (`session.rs:950-958`). The next draw writes `[128, 128, 255, 0]` instead of `[10, 10, 20, 10]`.

Control: a `cache_frame` of a neighbour index leaves the displayed entry alone, and the resident show of the displayed frame restores `[255, 128, 128, 128]`. The defect is specific to the same `FrameKey` with the same content id and extent.

Command used for the reproduction, in a throwaway copy of `ffe97ca9` with the probe test appended to `mod tests`:

```
CARGO_TARGET_DIR=/data/projects/ocelli-wt/target-f324 cargo test -p ocelli-wasm -j 3 f324_reproducer -- --test-threads=1 --nocapture
```

Observed on `ffe97ca9`:

```
after neighbour used=32
after accept used=121
after accept bytes=[255, 128, 128, 128]
control show bytes=[255, 128, 128, 128]
after defect cache_frame used=32
after defect show bytes=[128, 128, 128, 128]
table after accept used=112
table after accept bytes=[10, 10, 20, 10]
table after defect cache_frame used=16
table after defect show bytes=[128, 128, 255, 0]
```

Reachability from shipped callers:

- `cache_frame` has one shipped caller, `packages/core/src/stack-render.worker.ts:822`, inside `cacheFrame` (`791-840`), which runs only for a port frame carrying `prefetch: true` (`679-681`). The worker keeps the frame's mask and VOI LUT wires in `kept` (`825-832`) and, on a resident show, calls `show_resident` (`907`), then `applyFileLut` (`916`) and re-accepts the mask wire (`917-921`) before `presentFrame` (`922`). So a resident show repairs a maskless or tableless entry from the worker's own wire before the draw.
- The view's `prefetch(indices)` skips the shown index, every kept index and every requested index (`packages/core/src/stack-view.ts:1312`), and `show(index)` removes a queued prefetch for that index (`1297-1298`) and joins a dispatched one (`1006-1011`). So an ordinary prefetch never targets the displayed index. The one shipped route to the same `FrameKey` is a stack that lists the same URL and frame at two indices, which the view keys as one series and one key. Even then the resident show of either duplicate re-accepts the wires and draws the masked bytes.
- The folder viewer (`examples/folder-viewer/src/render-worker.js`) never calls `cache_frame`. It caches through `commit_cached_frame` (`packages/core/src/bulk.ts:384-387`) and its resident show (`render-worker.js:1663`) does not re-accept the mask or the table, so it relies on the entry. Its commit path always re-accepts (`2050-2079`), so it cannot reach the loss today. It would be the first victim of any future prefetch or any other displacement.
- A direct session host, including the native tests and `examples/folder-viewer/tests/remote_route.rs:834`, can reach the defect with the sequence above.

So the defect is real at the session ABI and breaks the documented invariant and the charge. No shipped caller draws wrong today. The residual risk is a transient budget undercount on a duplicate-key stack and a wrong draw in the folder viewer if a prefetch is ever added there.

## Scope, API and compatibility

In scope:

- `crates/ocelli-cache/src/image.rs`: add `ImageCache<CommittedFrame>::peek(&self, key, source) -> Option<&CommittedFrame>`, a query that is not a use, and express `is_resident` through it.
- `crates/ocelli-wasm/src/session.rs`: in `cache_frame`, when the resident entry under the same `FrameKey` answers for the same content id and extent, attach its `mask_shared()` and `voi_lut_shared()` to the new `CommittedFrame` before the insert.
- Tests named in the acceptance inventory.

Non-goals:

- No change to `commit_cached_frame` or `cache_committed_frame`. A commit is a new frame commit and still clears the displayed mask and table, and an omitted mask or table still leaves the newly committed frame unmasked or windowed.
- No change to `accept_presentation_mask` or `accept_voi_lut`. The identical accept stays a no-op when the entry holds the state.
- No behaviour change to `show_resident`, `show_voi_lut`, the raster, the worker or the folder viewer. Three worker comments are reworded to say that a first prefetch of a non-resident frame caches it bare and that a re-cache of a resident entry with the same content and extent keeps its mask and table.
- No new wasm export, no TS API change, no wire or event layout change.

Public signature:

```rust
impl ImageCache<CommittedFrame> {
    /// The resident frame under `key` when it answers for `source`, or `None`.
    #[must_use]
    pub fn peek(&self, key: &FrameKey, source: &CommittedSource) -> Option<&CommittedFrame>;
}
```

Compatibility: `insert`, `Displaced`, `set_budget`, `remove`, `get` and `is_resident` keep their answers. A same-content prefetch still displaces and still emits `Displaced`, now with the presentation state preserved and the same total charge, so it neither evicts a neighbour nor refuses where it admitted before (`crates/ocelli-cache/src/lru.rs:177-213` checks `would_admit` against the budget before removing the previous entry, and the preserved value has exactly the previous entry's bytes).

## Consumer and provider map

| Consumer / entry point | Concrete provider | Caller context / policy | Observable output |
|------------------------|-------------------|-------------------------|-------------------|
| `cache_frame` wasm export (`session.rs:2519`) | `Session::cache_frame` (`session.rs:439`) | Prefetch of a frame, same `FrameKey`, content id and extent as a resident entry | The entry keeps its mask and table, `used` unchanged, `Displaced` as before |
| `commit_cached_frame` wasm export (`session.rs:2468`) | `Session::commit_cached_frame` (`session.rs:632`) | Frame commit, unchanged | Commit clears the displayed mask and table, the accepts reattach |
| `accept_presentation_mask` (`session.rs:751`) | The session mask and the cache arm (`817-825`) | Unchanged | Identical accept is a no-op when the entry holds the mask |
| `accept_voi_lut` (`session.rs:860`) | `install_voi_lut` and `keep_voi_lut` | Unchanged | Identical accept returns before `keep_voi_lut` |
| `show_resident` (`session.rs:1030`) | The entry's `mask_shared()` and `voi_lut_shared()` (`1084-1092`, `1107-1111`) | Unchanged | A hit restores the entry's state |
| `stack-render.worker.ts` `cacheFrame` (`791-840`) | The `cache_frame` export | Unchanged caller | The entry keeps the state, the worker's resident show still re-accepts its wires |
| `examples/folder-viewer` render worker | `commit_cached_frame` and `show_resident` | No `cache_frame` | Unchanged |
| `ocelli-cache` users of `is_resident` | The refactored `peek` | Query only | The same answer, no recency move, no stale removal |

## State transitions and invariants

| Entry point / starting state | Input or event | Resulting state and output | Refusal and preserved state |
|------------------------------|----------------|----------------------------|-----------------------------|
| Resident entry, same content and extent | `cache_frame` | New samples replace the old, the mask and table are cloned by `Rc` bump, the entry reinserts, `Displaced` reports the old bytes, `used` unchanged | A refused insert leaves the new value out and the old entry resident and unchanged, exactly as `Lru::insert` does today. The preserved value has the old bytes, so it admits wherever the old one did |
| Resident entry, different content or extent | `cache_frame` | The old entry is displaced, the new entry is maskless and tableless, `used` drops to the new samples' own charge: the old mask and table charge is released, and the samples charge also changes when the extent does | No refusal change. The old mask belonged to other bytes or another extent |
| Resident entry, same content, mask disabled | `cache_frame` | The stored mask is preserved, the enable flag is session state and is untouched | A later re-enable draws the preserved mask |
| Displayed frame with a mask and table | `show_resident` of the displayed index | Adopts the entry and restores its mask and table | An absent kept mask draws unmasked, an absent table draws through the window, unchanged |
| Displayed frame with a mask and table | `commit_cached_frame` of the same content | The commit clears the displayed mask and table, the accepts reattach | An omitted mask or table leaves the new frame unmasked or windowed, unchanged |
| Displayed frame with a mask | identical `accept_presentation_mask` | No-op when the entry holds the mask | With the fix the entry holds it, so the no-op is truthful |
| Displayed frame with a table | identical `accept_voi_lut` | No-op when the entry holds the table | With the fix the entry holds it, so the no-op is truthful |
| Entry evicted | `cache_frame` | The new entry is maskless and tableless, nothing to preserve | The frame's mask and table left with the eviction |
| New stack epoch | `configure_stack` then `cache_frame` | An old-epoch entry with the same key, content and extent is preserved | The epoch gates the query and show. The frame's mask and table belong to its content |
| Snapshot restore | `restore_snapshot` | `keep_voi_lut` reattaches the bound table, the mask is not in the snapshot | A stripped or unbound item installs nothing, unchanged |
| Mask disable | flag-only `accept_presentation_mask` | The flag flips, the mask stays stored on the entry | A re-enable applies the stored mask, unchanged |

## Ownership, commit and recovery

| Resource or visible state | Acquired or staged by | Lifetime identity | Observable commit point | Failure and duplicate-operation behavior |
|---------------------------|-----------------------|-------------------|-------------------------|------------------------------------------|
| The accepted mask | `accept_presentation_mask`, one `Rc` shared by the session, the raster and the entry | The `(index, epoch, content)` triple the accept names | The cache arm's remove, attach and insert (`817-825`) | A refused mask stores nothing. An identical accept is a no-op |
| The frame's VOI LUT item | `accept_voi_lut`, one `Rc` held by the cache entry, while the viewport installs a deep clone of the descriptor | The same triple | `keep_voi_lut` (`932-942`) | A refused wire installs nothing and keeps no entry state |
| The prefetched samples | `cache_frame`, the ticketed bulk slot | The content id and extent | The `insert` (`491`) | The slot is consumed before the insert. A refused insert admits nothing |
| The preserved presentation handles | `cache_frame`'s `peek`, cloned into the new entry | The same content id and extent | The same `insert` | The handles are `Rc` bumps. The mask's `Rc` is also held by the session and the raster, so dropping the new entry leaves theirs. The table's `Rc` is the entry's own and the viewport holds a deep clone, so the new entry's clone keeps the allocation alive after the old entry is displaced |

An identical repeated prefetch of the same content and extent re-admits the same value with the same charge and reports `Displaced`. It does not duplicate the mask or table allocation, because the handles are the resident entry's own and are shared by reference count.

## Numbered acceptance inventory

| ID | Trigger and expected behavior | Test / observation | Wrong implementation rejected | Evidence stage / owner |
|----|-------------------------------|--------------------|-------------------------------|------------------------|
| AC1 | Commit a 2 by 2 frame of stored 40, accept the overlay mask with P-Value `0xFFFF`, `cache_frame` the same content id and extent at the same index, then `show_resident` the displayed frame and draw `[255, 128, 128, 128]` | `cache_frame_keeps_the_resident_frames_mask_on_a_same_content_recache` (`session_cache`, RED on `ffe97ca9`) | A maskless `CommittedFrame::new` insert, which draws `[128, 128, 128, 128]` | Implementation |
| AC2 | Commit stored `[40, 40, 240, -160]`, accept the two-entry 8-bit table first mapped at 40 with entries 10 and 20, `cache_frame` the same content and extent, `show_resident`, draw `[10, 10, 20, 10]` | `cache_frame_keeps_the_resident_frames_voi_lut_on_a_same_content_recache` (`session_cache`, RED on `ffe97ca9`) | A tableless insert, which drops the table at the show and draws `[128, 128, 255, 0]` | Implementation |
| AC3 | A `cache_frame` whose content id or extent differs from the resident entry's leaves the new entry maskless and tableless and drops the old charge | `cache_frame_does_not_keep_a_different_contents_presentation_state`, both the content and the extent variant (`session_cache`) | A preserve that does not compare the content id or the extent, so another frame inherits the mask | Implementation |
| AC4 | The same-content re-cache leaves `frame_cache_pressure().used` unchanged, emits `Displaced` with the old bytes, evicts nothing and refuses nothing | `cache_frame_preserves_the_presentation_charge_on_a_same_content_recache` (`session_cache`) | A preserve that charges the mask twice, or a remove and reinsert that loses `Displaced` | Implementation, RED on `ffe97ca9` and reproduced with the carry removed from `cache_frame`: `used` 32 against 121 |
| AC5 | A mask accepted under `enable` false survives a same-content re-cache and draws after a re-enable | `a_disabled_mask_survives_a_same_content_recache_and_reenables` (`session_cache`) | A preserve that drops a disabled mask, or one that enables it | Implementation, RED on `ffe97ca9` and reproduced with the carry removed: `used` 16 against 105 |
| AC6 | A mask and table accepted for a resident entry at index 1 survive a same-content prefetch of index 1 while index 0 is displayed, and a later resident show of index 1 draws them | `cache_frame_keeps_a_non_displayed_resident_entrys_presentation_state` (`session_cache`) | A preserve limited to the displayed index only | Implementation, RED on `ffe97ca9` and reproduced with the carry removed: `used` 32 against 217 |
| AC7 | `peek` returns the matching frame without moving recency and without removing a mismatched entry, and `is_resident` agrees with it. A different-content same-extent `cache_frame` still emits `Displaced`, and a refused re-cache leaves the resident entry resident and unchanged and emits only `Refused` | `peek_returns_the_matching_frame_without_moving_recency` and `peek_does_not_remove_a_mismatched_entry` (`ocelli-cache`), and `cache_frame_displaces_a_resident_entry_of_other_content` and `a_refused_recache_keeps_the_resident_entry_and_reports_only_refusal` (`session_cache`) | A `get`-based preserve, which ticks the entry, silently removes a stale one before the insert, and destroys the resident entry before a refusal | Implementation |
| AC8 | A re-commit of the same content id with an omitted mask or table still writes a bare entry, so a resident show of it draws `[128, 128, 128, 128]`, and the existing commit-clear tests stay green | `an_omitted_mask_leaves_the_newly_committed_frame_unmasked` (`session_cache`, extended with the same-content re-commit, its resident show and the table variant) | A preserve applied to the commit path, `cache_committed_frame`, which carries the displaced entry's mask or table onto the re-committed entry and draws it at the resident show | Regression, the extension passes on this tree and fails with that carry applied |
| AC9 | An identical mask re-accept still emits no event and re-charges nothing when the entry holds the mask | `an_identical_reaccept_does_not_charge_twice` (`session_cache`, unchanged) | A no-op accept that always reattaches, adding churn to every repeat | Regression |
| AC10 | The packaged worker's resident show of a kept frame with a mask still calls `show_resident`, then `accept_presentation_mask`, then draws | `caches a prefetched frame without commit or publish, then shows it resident` (`stack-render.worker.test.ts`, unchanged) | A worker change that reorders the accept before the show, or drops the wire | Regression |
| AC11 | The folder viewer's resident show still draws the frame's own mask and table from its entry | Its existing resident show browser case (`examples/folder-viewer/tests/browser`) | A folder-viewer prefetch that displaces the entry without re-accepting | External, operator |
| AC12 | While a second frame is displayed, a same-content same-extent prefetch of a resident frame reaches the carry and leaves the session mask, the installed table, the generation and the drawn bytes unchanged | `cache_frame_leaves_the_displayed_frames_mask_and_table_untouched` (`session_cache`) | A carry that sets `self.mask` to the prefetched entry's mask, or installs its table through `show_voi_lut` | Implementation, RED on `ffe97ca9` and reproduced with the carry removed: `[128, 128, 128, 128]` against `[255, 10, 10, 10]` |

## Approach

Recommended: preserve on re-cache (candidate 1).

- Add `ImageCache<CommittedFrame>::peek` beside `is_resident` in `crates/ocelli-cache/src/image.rs`. It reads through `Lru::peek`, matches the content id, columns and rows exactly, and returns the frame. `get` and `peek` share one private `committed_answers` predicate, and `is_resident` becomes `self.peek(...).is_some()`, so the content id and extent comparison exists once.
- In `Session::cache_frame` (`session.rs:439-496`), after the shape checks and before the `insert`, build the `CommittedSource` for the content id and the commit's columns and rows, `peek` the resident entry, and clone its `mask_shared()` and `voi_lut_shared()` onto the new `CommittedFrame`. Then insert as today.

Measured with this change in the throwaway copy: the mask probe draws `[255, 128, 128, 128]` and `used` stays 121 across the re-cache (16 bytes of masked samples at index 0 plus 16 bytes of plain samples at index 1). The table probe draws `[10, 10, 20, 10]` and `used` stays 112. The approach-time receipt in that copy was 117 passed, the 115 existing tests plus the two probes, which is a historical figure for that copy. On the integrated tree, on top of F-323, the suite is 134 passed and `ocelli-cache` is 38 lib tests, and the AC8 extension adds no test of its own.

Rejected alternatives:

- Candidate 2, reattach on a no-op accept. It only repairs a route where the identical accept is repeated after the loss, and it needs a new in-place mutation of a resident entry with budget accounting, or a remove and reinsert that emits `Displaced` and breaks the documented "no cache churn" of the no-op. It does not restore the charge when no repeat arrives, and it does not cover a host that accepts once and prefetches later.
- Candidate 3, skip the insert when the resident entry already answers for the content and extent. This is the smallest diff, about six lines in one file, and it preserves the state and the charge. It is rejected because it stops refreshing the entry's recency, so a prefetched frame that is the least recently used can be evicted before its show and fetched again, and it drops the `Displaced` event that a re-admission reports today. It also relies on the content id alone, so it would skip a re-cache whose samples the caller expected to refresh.
- Candidate 4, keep the session's mask on a same-index `show_resident` when the entry is maskless. This contradicts `session.rs:1074-1082` and `viewport.md:326-329`, which make the entry's kept state the authority for a resident show. It also cannot tell a mask the frame never had from one the entry lost.
- Candidate 5, remove and reinsert with the preserved handles. It loses the `Displaced` event and the old bytes it reports, so it changes the cache's event contract for no benefit over candidate 1.

## Dependencies, write ownership and resources

Depends on F-231 (`CommittedFrame`, `ImageCache`, `show_resident`), F-247 (the mask and its charge), F-300 (the table and its charge) and F-301 (`cache_frame`). All are done.

Write set: `crates/ocelli-cache/src/image.rs`, `crates/ocelli-wasm/src/session.rs`, the tests in those two files, and comment-only edits in `packages/core/src/stack-render.worker.ts` and `packages/core/src/stack-render.worker.test.ts`. `docs/lld/cache.md`, `docs/lld/public-api.md` and `docs/lld/viewport.md:696-700` are touched by `/complete-feature`, not by implementation. No other writer may touch `session.rs` concurrently, because the session tests and the wasm exports share it.

No GPU, browser, corpus or external resource is needed. No `unsafe`, no allocation in the render loop, no pixel across the boundary.

## Verification and evidence reuse

Focused checks:

```
bin/ocelli.sh check ocelli-cache
bin/ocelli.sh check ocelli-wasm
bin/ocelli.sh test ocelli-cache
bin/ocelli.sh test ocelli-wasm
bin/ocelli.sh clippy ocelli-cache
bin/ocelli.sh clippy ocelli-wasm
bin/ocelli.sh fmt
```

The final profile is the sprint's gate set. The evidence is native unit tests only. No external observation is invalidated. AC11 reuses the folder viewer's existing browser evidence and is the operator's to re-run if the folder viewer ever prefetches.

## Boundary and tier

- wasm-bindgen: not touched, `ocelli-wasm` only through the existing `cache_frame` export
- Pixels across the boundary: no
- Render-loop allocation: none, the `Rc` clones are reference-count bumps and the insert's allocation is the existing admission allocation outside the render loop
- unsafe: none
- Tier A (WebGPU): n/a, this is the CPU raster's presentation state
- Tier B (WebGL2): n/a
- Tier C (CPU): full, the session and the CPU raster are the only consumers

## Tests

| Category | What it proves | Where |
|----------|----------------|-------|
| unit | The mask survives a same-content re-cache and draws 255 where the P-Value mask sets a bit (PS3.3 C.9.2, P-Value `0xFFFF`, consumer scale `65535 * 255 / 65535`) | `crates/ocelli-wasm/src/session.rs`, `session_cache` |
| unit | The table survives a same-content re-cache and draws the entries 10 and 20 for stored 40 and 240, and the first entry for -160 (PS3.3 C.11.2.1.1, first mapped 40, 8 bits, declared 2) | `crates/ocelli-wasm/src/session.rs`, `session_cache` |
| unit | A different content or extent does not inherit the state, and the charge drops | `crates/ocelli-wasm/src/session.rs`, `session_cache` |
| unit | The charge is unchanged across the re-cache and `Displaced` still reports the old bytes | `crates/ocelli-wasm/src/session.rs`, `session_cache` |
| unit | `peek` is a query that is not a use and `is_resident` agrees with it | `crates/ocelli-cache/src/image.rs` |
| regression | The commit clear, the same-content re-commit's bare entry and its resident show, the no-op accept, the worker's accept order and the folder viewer's resident show are unchanged | The named existing tests, and `an_omitted_mask_leaves_the_newly_committed_frame_unmasked` for the re-commit |

## Parity surface covered

None. This is an internal cache invariant, not a cornerstone3D behaviour row.

## Deviations

None.

## LLD impact

- `docs/lld/cache.md:529-534` must be corrected to say `CommittedFrame` carries the samples, the mask and the table, and that `Budgeted::bytes` charges all three. It must state that a same-content same-extent re-cache preserves them.
- `docs/lld/cache.md:518-527` must name the new public `ImageCache::peek` beside `get`, and say that `get` and `peek` share the one `committed_answers` predicate, that `is_resident` reads through `peek`, and that a query moves no recency and removes no mismatch.
- `docs/lld/cache.md:548-558` must say that a same-content same-extent re-cache keeps the resident entry's mask and table and its charge, so the paragraph's residency rule and the state a resident show restores stay true.
- `docs/lld/cache.md:540-546` must name `cache_frame` beside `commit_cached_frame` as a filler of the cache.
- `docs/lld/public-api.md:843-850` gains one sentence: a prefetched frame that re-caches a resident entry with the same content id and extent keeps that entry's mask and table.
- `docs/lld/viewport.md:696-700`, the paragraph that describes `cache_frame`, must gain the same sentence: a prefetch that re-caches a resident entry with the same content id and extent keeps that entry's mask and table. `docs/lld/pixel-pipeline.md` is already correct.

## User-facing documentation impact

No change. The shipped stack worker repairs the state from its kept wires, and the folder viewer never prefetches, so no drawn bytes change today, though the frame cache pressure on a duplicate-key stack now counts the kept mask and table.

## Open questions

Resolved by the operator's decision of 2026-12-16 to land the F-322 CPU work
and both defects in S53.1.

- Sprint and ID. F-324 in S53.1, after F-323.
- LLD correction ownership. This story corrects `docs/lld/cache.md:529-534`
  and `540` at completion.
- Defense in depth. No reattach on a no-op accept, as recommended.
- Duplicate-key stacks. Out of scope. The view keeps accepting a stack that
  lists the same URL and frame twice, and the invariant this story keeps
  holds for it.
