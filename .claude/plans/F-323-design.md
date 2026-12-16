# F-323, A mask or VOI LUT accept attaches only to the cache entry that answers for the displayed content and extent

**Status**: approved
**Epic ref**: E17.17
**Sprint**: S53.1
**Estimate**: 1w

Approved by the operator's decision of 2026-12-15 to fix the defect as recommended.

## Normative source, transcribed

### The operator's decision, `docs/sprints/allocation.json`

> Operator decision 2026-12-15. Found by an independent review of the F-322 CPU
> experiments. At ffe97ca9 crates/ocelli-wasm/src/session.rs:818 and :934 remove
> whatever entry sits under the displayed frame's stack key and reinsert it
> under the displayed content id, so a prefetch that replaced the entry is
> relabelled and a later resident show draws its pixels. Predates S53.1.

### `CLAUDE.md`, the thing to hold in mind

> The dangerous defect here is not the crash, it is the pixel that is quietly
> wrong.

### HLD section 8, memory and cache, `docs/hld/06-memory-and-cache.md:20`

> One budget, three tiers, explicit eviction. Encoded bytes are transient and
> dropped as soon as a frame decodes. Decoded frames sit in an LRU sized by the
> caller. GPU textures are their own tier with their own pressure signal,
> because evicting a texture and evicting a frame have very different costs.

### HLD section 20, cache and allocation discipline, `docs/hld/17-cache-and-allocation.md:33`

> **No allocation in the render loop.** Pre-size everything at viewport
> creation. A frame that allocates is a frame that can stutter.

and `docs/hld/17-cache-and-allocation.md:39`

> **Reuse staging buffers by size class.** Texture uploads should draw from a
> small pool, not allocate.

### HLD section 31, differentiating capabilities, `docs/hld/26-differentiating-capabilities.md:80`

> **Results stay resident on the GPU** wherever the consumer is the renderer. A
> segmentation mask should never round-trip through JavaScript to be drawn.

### LLD, the cache lookup, `docs/lld/cache.md:522-524`

> `ImageCache<CommittedFrame>::get` presents a `CommittedSource`, the content
> id with the `columns` and `rows` the commit named, and compares all three
> exactly.

### LLD, residency and the resident show, `docs/lld/cache.md:548-555`

> **Residency is a query that is not a use.** `is_resident` reads through
> `Lru::peek`, which moves no tick, and removes nothing on a mismatch.
> `show_resident` is the use. It refuses any index but the viewport's
> selected one with the `Selection` refusal and draws nothing, a hit copies
> the samples into the displayed frame's two buffers and adopts it with
> generation 0, a mismatch is F-224's stale removal and leaves the display as
> it was, and a miss changes nothing. **The displayed frame is outside the
> budget.**

### LLD, the mask accept, `docs/lld/public-api.md:126-128`

> the render module's `accept_presentation_mask`
> accepts it beside the frame commit, so the library surface still sees only
> the page's toggle, the two reply headers and the notice text.

### LLD, the VOI LUT accept, `docs/lld/viewport.md:326-329`

> The render session's `accept_voi_lut` installs a wire only for the displayed
> commit, by index, epoch and content, keeps the table on that frame's cache
> entry, reinstalls it on a resident show and drops the installed table at
> every commit and at a show of a frame without one.

### HLD section 25.1, tolerance, `docs/hld/22-testing-and-tolerance.md:50`

> A tolerance change is a pull request with a rationale, reviewed like code.

### HLD section 27.2 and 27.3, `docs/hld/24-agent-code-standards.md:47-48` and `:60`

> R2 | Tests derive from the spec or the oracle, never from reading the
> implementation
>
> R3 | Every function doing pixel arithmetic needs a fixture test with
> hand-computed values, citing the DICOM section
>
> That a new test would actually fail if the code were wrong. Mutate one
> constant, re-run, confirm it goes red.

## What the specification does not cover

The LLD says "keeps the table on that frame's cache entry". It does not say
what an accept does when no entry under the key answers for the displayed
content and extent, because a prefetch replaced it or because it was evicted.
This plan makes that case explicit. The accept leaves the key's occupant
untouched and creates no entry, while still applying the mask or table to the
displayed frame. Leaving the occupant untouched and creating no entry is the
rule the mask accept's own doc comment already states for an evicted entry,
extended to a replacement.

Nothing DICOM. This is cache identity and state handling, with no new pixel
arithmetic. The pixel arithmetic it draws through is the existing LUT chain
and overlay, already covered by its own fixtures.

## Problem and reproducer

At `ffe97ca9`, `crates/ocelli-wasm/src/session.rs:818` removes whatever entry
sits under the displayed frame's stack key and reinserts it labelled
`ContentId(content)` of the displayed frame. `crates/ocelli-wasm/src/session.rs:934`
does the same in `keep_voi_lut`. A `cache_frame` between the commit and the
accept can put other bytes and another content id under the same `FrameKey`,
because a key is the series, the instance and the frame, and the content id
hashes the bytes. The relabel then makes the replacement answer for the
displayed content. A later `show_resident(index, epoch, content, columns,
rows)` hits it and draws the replacement's samples.

The session-level reproducer, using only session exports:

1. `configure_stack` one key and get an epoch.
2. `bind_cpu`.
3. `commit_cached_frame` content C0 at index 0, 2 by 2, four samples of 10.0.
4. `cache_frame` content C1 at index 0, the same epoch, four samples of 200.0.
5. `accept_presentation_mask` or `accept_voi_lut` for index 0, the epoch and C0.
6. `show_resident(0, epoch, C0, 2, 2)` returns `Ok(1)` and draws the
   replacement's samples, so the draw is not the displayed frame's own bytes,
   which the tests assert as `255` on the overlay bit and `[10, 10, 20, 10]`
   through the table. The replacement's stored samples are 200.

Expected: the replacement keeps C1, the accept attaches only to the entry that
answers for C0, and the show returns `Ok(0)` with the displayed frame unchanged.

## Scope, API and compatibility

In scope: the mask accept arm in `accept_presentation_mask`, the
`keep_voi_lut` body, and the ten session tests that pin them:
`a_mask_accept_leaves_a_prefetched_replacement_alone`,
`a_voi_lut_accept_leaves_a_prefetched_replacement_alone`,
`a_voi_lut_disable_leaves_a_prefetched_replacement_alone`,
`a_non_square_frame_is_charged_its_mask_beside_its_samples`,
`a_mask_accept_leaves_same_content_other_extent_alone`,
`keep_voi_lut_refuses_a_triple_that_is_not_the_displayed_one`,
`a_voi_lut_accept_leaves_a_same_content_transposed_extent_alone`,
`keep_voi_lut_refuses_a_triple_whose_index_is_not_the_displayed_one`,
`a_snapshot_restore_leaves_a_prefetched_replacement_alone` and
`a_mask_disable_leaves_a_prefetched_replacement_alone`, with the `cache_at`
prefetch helper they share.

Non-goals: the worker-level display batch, the F-322 resident handle and plane
reuse, the samples `Rc` charge, and every other experiment on
`exp/f322-all2`. Those are separate stories and are not ported here.

No public signature changes. No new export, command kind or ring kind. No wire
or data layout changes. The refusal policy is unchanged: a refused or stale
accept still leaves stage 2, the bitmap and the readback as they were. A
repeated identical mask accept, or a repeated identical VOI LUT accept with
enable 1, still changes nothing.

## Consumer and provider map

| Consumer / entry point | Concrete provider | Caller context / policy | Observable output |
|------------------------|-------------------|-------------------------|-------------------|
| `accept_presentation_mask` (`session.rs:755`) | `ImageCache::is_resident` (`crates/ocelli-cache/src/image.rs:934`), then `remove` and `insert` | The displayed commit's `(index, epoch, content)` and its committed extent | The mask charges the entry that answers for the displayed content and extent, or no entry changes |
| `accept_voi_lut` (`session.rs:886`) | `keep_voi_lut` (`session.rs:961`), same `is_resident` predicate | Enable 1 installs, enable 0 drops, both after `displays_identity` | The table sits only on the entry that answers for the displayed content and extent |
| `show_resident` (`session.rs:1076`) | `ImageCache::get` with `CommittedSource` | The selected index, epoch, content and extent | A hit draws, a stale mismatch removes the entry and returns 0, a miss changes nothing |
| `frame_resident` (`session.rs:1036`) | `ImageCache::is_resident` | The same triple and extent | A query that moves no recency and removes nothing |
| `cache_frame` (`session.rs:439`) | `ImageCache::insert` | A prefetch under the stack key | A replacement under the key with its own content id and extent |
| `commit_cached_frame` (`session.rs:632`) | `commit_selected_frame` then `cache_committed_frame` | The displayed commit | The cache holds the committed content under the key |
| `set_frame_budget` (`session.rs:595`) | `ImageCache::set_budget` | The caller's budget | Evictions, then one budget-changed event, then pressure if the band crossed |
| `configure_stack` (`session.rs:374`) | `Session::clear_selected_source` and the epoch bump | A new stack | A stale epoch answers 0 to every query and show |

The owner of the identity predicate is `ocelli-cache`. The session owns the
policy that an accept never creates an entry and never relabels one. No units
or rounding are involved.

## State transitions and invariants

| Entry point / starting state | Input or event | Resulting state and output | Refusal and preserved state |
|------------------------------|----------------|----------------------------|-----------------------------|
| Cache holds C0 under key K, C0 displayed | `cache_frame` C1 at the same index and epoch | K holds C1, C0 is gone, the display and drawn bytes stay | A shape, epoch or ticket refusal caches nothing |
| Cache holds C1 under K, C0 displayed | Mask accept for C0 | `is_resident(K, C0, extent)` is false, K keeps C1, no event, mask applies to the displayed frame | A stale identity refuses before the cache arm |
| Cache holds C1 under K, C0 displayed | VOI LUT accept enable 1 for C0 | K keeps C1, the table installs on stage 2 for the displayed frame, no cache event | A refused wire leaves stage 2 as it was |
| Cache holds C1 under K, C0 displayed | VOI LUT accept enable 0 for C0 | K keeps C1, the table drops from stage 2 and the window under it returns | A stale identity refuses |
| Cache holds C1 under K, C0 displayed | Mask disable, `enable` false, for C0 | K keeps C1, the disabled mask applies no overlay to the displayed frame, no cache event | A stale identity refuses before the cache arm |
| Cache holds C1 under K, C0 displayed | Snapshot restore bound to C0 | K keeps C1, C0's table installs on stage 2 for the displayed frame, no cache event | A refused restore leaves the viewport as it was |
| Cache holds C0 under K, C0 displayed | Mask accept for C0 | C0 is removed, carries the mask, reinserts under K, admission events follow | An insert refusal leaves the displayed masked frame usable and uncached |
| Cache holds C0 under K, C0 displayed | VOI LUT accept enable 1 for C0 | C0 is removed, carries the table, reinserts under K | Same admission rule |
| Cache holds C1 under K, C0 displayed | `show_resident` for C0 | Stale mismatch removes C1, returns 0, display unchanged | A wrong epoch returns 0 without touching the entry |
| Cache empty under K, C0 displayed | Mask or VOI LUT accept for C0 | No entry is created, the displayed frame keeps its mask or table | Already evicted stays gone |
| Any cached state | `configure_stack` | New epoch, the display is cleared, a query or show at the new epoch finds the kept entry under an unchanged key, and a stale epoch answers 0 to both | The cache is kept |

The invariant that spans consumers: a `FrameKey` names a slot, and the content
id plus extent name what answers in it. An accept attaches presentation state
to what answers, never to the slot.

## Ownership, commit and recovery

| Resource or visible state | Acquired or staged by | Lifetime identity | Observable commit point | Failure and duplicate-operation behavior |
|---------------------------|-----------------------|-------------------|-------------------------|------------------------------------------|
| One cache entry under a `FrameKey` | `cache_frame`, `commit_cached_frame` | Key plus content id plus extent | The `insert` admission | A refused insert leaves the key empty or as it was, the displayed frame stays usable |
| The displayed frame's mask | `accept_presentation_mask` | The displayed `(index, epoch, content)` and extent | `apply_mask_to_raster` then the cache reinsert | A refused mask stores nothing, the frame draws unmasked |
| The installed VOI LUT item | `accept_voi_lut` | The displayed `(index, epoch, content)` | `install_voi_lut` then the cache reinsert | A refused wire leaves stage 2 as it was |

The cache reinsert is after the visible commit point. A refused insert therefore
leaves the displayed masked frame or table usable and uncached, which is the
existing documented behaviour. A repeated identical mask accept, or a repeated
identical VOI LUT accept with enable 1, returns before the cache arm and
re-charges nothing. A repeated enable 0 takes `keep_voi_lut` with no table, which
removes the resident entry and reinserts it, so it pushes no cache event, leaves
the identity as it was, clears any table the entry still holds, lowers the charge
by that table's bytes when it held one, and moves the entry's recency.

Validity of a cached answer is the content id and the exact extent. The fix
validates both with `is_resident` before the removal. A refused or stale accept
must not replace the last usable displayed frame, and the tests below follow a
valid draw, a replacement, an accept and a valid retry.

## Numbered acceptance inventory

| ID | Trigger and expected behavior | Test / observation | Wrong implementation rejected | Evidence stage / owner |
|----|-------------------------------|--------------------|-------------------------------|------------------------|
| AC1 | A mask accept for the displayed content attaches the mask only to the entry that answers for that content and extent. A replacement under the same key keeps its own content id and extent. | `a_mask_accept_leaves_a_prefetched_replacement_alone` | Removing whatever sits under the key and relabelling it as the displayed content | implementation |
| AC2 | A VOI LUT accept for the displayed content, enable 1, attaches the table only to the entry that answers for that content and extent. | `a_voi_lut_accept_leaves_a_prefetched_replacement_alone` | Same relabel in `keep_voi_lut` | implementation |
| AC3 | A VOI LUT accept enable 0 for the displayed content drops the table from stage 2 and from the matching entry only, and leaves a replacement alone. | `a_voi_lut_disable_leaves_a_prefetched_replacement_alone`, plus the existing `a_voi_lut_belongs_to_its_frame_across_commits_and_resident_shows` | An enable 0 that relabels or removes a replacement | implementation |
| AC4 | The displayed frame still draws its own committed samples through its own mask or table, and the tests assert the post-accept bytes. | Both replacement tests assert the drawn bytes and the presented frame | A fix that drops the displayed frame's presentation state | implementation |
| AC5 | A resident show for the displayed content finds the replacement as a stale entry, removes it (F-224), returns 0, and leaves the displayed frame as it was. | Both replacement tests assert `Ok(0)`, `stored_samples` and the redrawn presented frame | A relabelled replacement that answers the show and draws 200 | implementation |
| AC6 | An entry that was already evicted stays absent, and no unrelated entry is created under the key. | Existing `a_mask_growth_past_the_budget_refuses_and_keeps_the_display_usable` and `a_mask_growth_evicts_a_neighbour_and_keeps_the_display_usable` | An accept that inserts a bare entry when the lookup misses | implementation |
| AC7 | The predicate is by content id and both axes, not by key and not by pixel count. | `a_non_square_frame_is_charged_its_mask_beside_its_samples` for the mask arm's axes, `a_mask_accept_leaves_same_content_other_extent_alone` for its extent, `a_voi_lut_accept_leaves_a_same_content_transposed_extent_alone` for the VOI LUT arm's axes, plus the existing `a_mask_extent_that_only_swaps_the_axes_refuses` | A key-only check, which is the defect, a content-only check that accepts another extent, or a pixel-count check that accepts a transposed extent | implementation |
| AC8 | No tolerance, reference image, threshold or existing assertion changes. | The unchanged suite, `cargo test --workspace` | A tolerance or assertion edit hidden in the diff | implementation |
| AC9 | The adopted-payload triple is the callers' invariant, and the guard enforces all three parts of it: a direct `keep_voi_lut` call whose content is not the displayed one refuses before the cache arm, so the entry under the key keeps its content, extent, charge and absence of a table, and a call whose index is not the displayed one refuses on the index alone even when the content id and the extent match. | `keep_voi_lut_refuses_a_triple_that_is_not_the_displayed_one` for the content half and `keep_voi_lut_refuses_a_triple_whose_index_is_not_the_displayed_one` for the index half | A guard that ignores the mismatch and attaches the displayed frame's table to the resident entry, or one that checks the content only and attaches across a different index | implementation |
| AC10 | A snapshot restore and a wire-form mask disable compose the same guarded arms: each installs or drops its stage 2 state for the displayed frame and leaves a prefetch replacement under the displayed key alone, with its own content id, extent and charge. | `a_snapshot_restore_leaves_a_prefetched_replacement_alone` and `a_mask_disable_leaves_a_prefetched_replacement_alone` | The pre-fix bodies, which remove whatever sits under the key and relabel it | implementation |

## Approach

The smallest change is one predicate in each arm, reusing `ImageCache::is_resident`
(`crates/ocelli-cache/src/image.rs:934`), which reads through `Lru::peek` and
moves no recency.

- Mask arm, `crates/ocelli-wasm/src/session.rs:825-840`: build
  `CommittedSource { content: ContentId(content), columns: displayed.columns,
  rows: displayed.rows }` from the `displayed` payload already in scope, and
  remove and reinsert only when `is_resident` answers true.
- `keep_voi_lut`, `crates/ocelli-wasm/src/session.rs:961-988`: the displayed
  triple is the callers' invariant, not part of the residency predicate.
  `accept_voi_lut` checks `displays_identity` first (`:895`, the predicate at
  `:692-703`), and `restore_snapshot` passes a bound triple only when it equals
  `displayed_identity` (`:1521-1539`), so every caller already names the
  displayed frame. The guard
  enforces that invariant: it returns before touching the cache when `index` or
  `content` differs, and it supplies the extent the `CommittedSource` needs.
  The residency predicate itself is `is_resident`, and the body returns without
  touching the cache when it answers false. The `remove` after the query cannot
  miss, because `is_resident` peeked the same entry.

Rejected alternatives:

- Remove first and compare after. The removal loses the entry and moves its
  recency, and a mismatch cannot restore the entry, so the cache would lose a
  prefetch that the accept had no business touching.
- Compare only the key. That is the defect.
- Add a new cache lookup method. `is_resident` already has exactly this
  predicate and the documented "query is not a use" semantics.
- Compare the pixel count only. A transposed extent indexes different pixels,
  which the existing mask extent test already rejects.

No new trait, generic, wrapper or feature flag.

## Dependencies, write ownership and resources

- Declared: E17.8 and F-301 own the stack viewport and its resident show.
- Source-level: `ocelli-cache`'s `ImageCache::is_resident` and
  `CommittedSource`, already public and already used by `frame_resident`.
- Single writer file: `crates/ocelli-wasm/src/session.rs`. No other file needs
  to change for the fix. The ten tests live in that file's test module:
  `a_mask_accept_leaves_a_prefetched_replacement_alone`,
  `a_voi_lut_accept_leaves_a_prefetched_replacement_alone`,
  `a_voi_lut_disable_leaves_a_prefetched_replacement_alone`,
  `a_non_square_frame_is_charged_its_mask_beside_its_samples`,
  `a_mask_accept_leaves_same_content_other_extent_alone`,
  `keep_voi_lut_refuses_a_triple_that_is_not_the_displayed_one`,
  `a_voi_lut_accept_leaves_a_same_content_transposed_extent_alone`,
  `keep_voi_lut_refuses_a_triple_whose_index_is_not_the_displayed_one`,
  `a_snapshot_restore_leaves_a_prefetched_replacement_alone` and
  `a_mask_disable_leaves_a_prefetched_replacement_alone`, with the `cache_at`
  prefetch helper.
- No ledger, shader, GPU or browser resource. The change is CPU-side cache
  identity.

## Verification and evidence reuse

Focused checks, all native:

```bash
CARGO_TARGET_DIR=/data/projects/ocelli-wt/target-f323 cargo test -p ocelli-wasm a_mask_accept_leaves_a_prefetched_replacement_alone
CARGO_TARGET_DIR=/data/projects/ocelli-wt/target-f323 cargo test -p ocelli-wasm a_voi_lut_accept_leaves_a_prefetched_replacement_alone
CARGO_TARGET_DIR=/data/projects/ocelli-wt/target-f323 cargo test -p ocelli-wasm a_non_square_frame_is_charged_its_mask_beside_its_samples
CARGO_TARGET_DIR=/data/projects/ocelli-wt/target-f323 cargo test -p ocelli-wasm a_mask_accept_leaves_same_content_other_extent_alone
CARGO_TARGET_DIR=/data/projects/ocelli-wt/target-f323 cargo test -p ocelli-wasm a_voi_lut_disable_leaves_a_prefetched_replacement_alone
CARGO_TARGET_DIR=/data/projects/ocelli-wt/target-f323 cargo test -p ocelli-wasm keep_voi_lut_refuses_a_triple_that_is_not_the_displayed_one
CARGO_TARGET_DIR=/data/projects/ocelli-wt/target-f323 cargo test -p ocelli-wasm a_voi_lut_accept_leaves_a_same_content_transposed_extent_alone
CARGO_TARGET_DIR=/data/projects/ocelli-wt/target-f323 cargo test -p ocelli-wasm keep_voi_lut_refuses_a_triple_whose_index_is_not_the_displayed_one
CARGO_TARGET_DIR=/data/projects/ocelli-wt/target-f323 cargo test -p ocelli-wasm a_snapshot_restore_leaves_a_prefetched_replacement_alone
CARGO_TARGET_DIR=/data/projects/ocelli-wt/target-f323 cargo test -p ocelli-wasm a_mask_disable_leaves_a_prefetched_replacement_alone
```

The final set named by the story:

```bash
cargo fmt --check
cargo clippy --workspace --all-targets -j 3 -- -D warnings
cargo clippy -p ocelli-wasm --target wasm32-unknown-unknown --no-deps --all-targets -j 3 -- -D warnings
cargo test --workspace -j 3
cargo test -p ocelli-wasm -j 3
cargo test -p ocelli-wasm -j 3 --lib
cargo test -p ocelli-wasm -j 3 --features conformance-worker
cargo test -p ocelli-wasm -j 3 --features waveform-worker
cargo test -p ocelli-wasm -j 3 --features render-worker
cargo test -p ocelli-wasm -j 3 --features video-worker
cargo test -p ocelli-wasm -j 3 --features mpeg2-worker
cargo test -p ocelli-wasm -j 3 --features decode-worker
cargo test -p ocelli-wasm -j 3 --features volume-worker
npx vitest run packages/core packages/react
python3 scripts/backlog_check.py
python3 scripts/deviation_check.py
```

Evidence is invalidated by any change to the staged tree. The mutation proof is
part of acceptance: swap the two axes in both predicates and confirm the
non-square charge test goes red, remove the extent from the predicate and confirm
the same-content other-extent test and
`a_voi_lut_accept_leaves_a_same_content_transposed_extent_alone` go red, then
restore both and confirm green. The pre-fix bodies confirm the two accept
replacement tests, the VOI LUT disable test, the VOI LUT transposed extent test,
the snapshot restore test and the mask disable test go red, then the fix goes
back. Ignore the adopted-payload mismatch in `keep_voi_lut` and confirm
`keep_voi_lut_refuses_a_triple_that_is_not_the_displayed_one` goes red on the
charge, then drop the index half of the same guard and confirm
`keep_voi_lut_refuses_a_triple_whose_index_is_not_the_displayed_one` goes red,
then restore the guard and confirm green.

## Boundary and tier

- wasm-bindgen: not touched, `ocelli-wasm` only
- Pixels across the boundary: no
- Render-loop allocation: none, the fix adds no allocation and removes none
- unsafe: none
- Tier A (WebGPU): full, the accept and the cache identity are tier independent
- Tier B (WebGL2): full, the same
- Tier C (CPU): full, the CPU raster reads the same session cache and the same
  displayed samples

## Tests

| Category | What it proves | Where |
|----------|----------------|-------|
| `unit` | A mask accept leaves a prefetched replacement alone and the displayed frame still draws its own masked bytes | `crates/ocelli-wasm/src/session.rs`, `a_mask_accept_leaves_a_prefetched_replacement_alone` |
| `unit` | A VOI LUT accept leaves a prefetched replacement alone and the displayed frame still draws through its own table | `crates/ocelli-wasm/src/session.rs`, `a_voi_lut_accept_leaves_a_prefetched_replacement_alone` |
| `unit` | A VOI LUT enable 0 drops the table from stage 2 and leaves a prefetched replacement alone | `crates/ocelli-wasm/src/session.rs`, `a_voi_lut_disable_leaves_a_prefetched_replacement_alone` |
| `unit` | A non-square resident frame still charges its own mask beside its own samples, so the predicate reads both axes | `crates/ocelli-wasm/src/session.rs`, `a_non_square_frame_is_charged_its_mask_beside_its_samples` |
| `unit` | A same-content entry at another extent is not charged a mask for the displayed frame | `crates/ocelli-wasm/src/session.rs`, `a_mask_accept_leaves_same_content_other_extent_alone` |
| `unit` | A same-content entry at a transposed extent is not charged a VOI LUT for the displayed frame, so the VOI LUT arm's predicate reads both axes | `crates/ocelli-wasm/src/session.rs`, `a_voi_lut_accept_leaves_a_same_content_transposed_extent_alone` |
| `unit` | A direct `keep_voi_lut` call with a content that is not the displayed one refuses before the cache arm, leaving the entry's content, extent, charge and table absence untouched | `crates/ocelli-wasm/src/session.rs`, `keep_voi_lut_refuses_a_triple_that_is_not_the_displayed_one` |
| `unit` | A direct `keep_voi_lut` call whose index is not the displayed one refuses on the index alone, even with the same content id and extent, leaving the entry's charge and table absence untouched | `crates/ocelli-wasm/src/session.rs`, `keep_voi_lut_refuses_a_triple_whose_index_is_not_the_displayed_one` |
| `unit` | A snapshot restore of the displayed frame's table leaves a prefetch replacement under its key alone: the table installs on stage 2 and the replacement keeps its content id, extent and charge | `crates/ocelli-wasm/src/session.rs`, `a_snapshot_restore_leaves_a_prefetched_replacement_alone` |
| `unit` | A wire-form mask disable leaves a prefetch replacement under the displayed key alone: the displayed frame draws unmasked and the replacement keeps its content id, extent and charge | `crates/ocelli-wasm/src/session.rs`, `a_mask_disable_leaves_a_prefetched_replacement_alone` |
| `unit` | The existing mask charge, eviction, extent and stale cases still hold | The unchanged mask and VOI LUT tests in the same module |

`fixture` is not applicable: the fix adds no pixel arithmetic. It changes which
cached entry a later show may draw, and the drawn bytes it asserts come from the
existing hand-computed mask and VOI LUT fixtures, PS3.3 C.9.2 and C.11.2.

## Parity surface covered

None directly. `docs/hld/B-parity-surface.md:27` lists VOI LUT functions, which
this story does not change. The mask is a named divergence from cornerstone3D
5.8.2, not a parity row.

## Deviations

None.

## LLD impact

`docs/lld/viewport.md:326-329` says the render session's `accept_voi_lut`
"keeps the table on that frame's cache entry". After this fix that becomes
precise: the entry that answers for the frame's content and extent, with a
prefetched replacement left untouched. `/complete-feature` step 9 updates that
sentence.

`docs/lld/public-api.md:126-128` says only that the render module's
`accept_presentation_mask` accepts the wire beside the frame commit, so the
library surface sees the toggle, the two reply headers and the notice text. It
states no cache entry and no charge, so it needs no new prose for the mask or
table cache charge: the charge is a cache fact, and `docs/lld/cache.md:522-524`
already fixes the lookup to the content id and both axes, which is the rule the
charge follows.

`docs/lld/cache.md` already states that exact lookup (`:522-524`) and the
query-is-not-a-use rule (`:548-555`), so it needs no change.

## User-facing documentation impact

No change. `README.md:149` says a stack view keeps the frames it decoded in its
own cache. `examples/folder-viewer/src/use.html:440` and `:444` already say a
`showResident` miss or stale entry returns false and removes the entry, which is
the behaviour the fix restores. `examples/folder-viewer/src/more.html` describes
the mask and the VOI LUT as frame state, not as cache identity. The defect is
internal, so no user-facing sentence is added.

## Open questions

None.

## Found during review, out of scope

Review pass 3 found this adjacent gap. It is present at `ffe97ca9` and is not a
regression from F-323, so this story does not change it.

A prefetch that puts the same content id at the same extent under a resident key
replaces the entry with a fresh `CommittedFrame` that carries no mask and no VOI
LUT item (`crates/ocelli-wasm/src/session.rs:490-491`). Only a repeated
identical accept, including a repeated identical VOI LUT accept with enable 1,
returns before the cache arm, which is the documented no-op, so the replacement
is not re-attached by that call. A later `show_resident` of the displayed frame
therefore restores no mask and no table and draws unmasked or windowed.

Filed separately: either a no-op accept must reattach when the resident entry
lost its presentation state, or `cache_frame` must preserve the entry's mask and
table when the content id and extent match.
