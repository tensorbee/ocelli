# F-203 slice B, microscope pass 2

- Story: F-203 slice B, ocelli-render background mode and presence mask
- Branch: work/f-203-render-glm-s49, worktree ocelli-wt/f203r
- HEAD: bed14d19 (fix round 1), parent 349da741 (slice), base 0ee199ad
- Reviewed: the fix round as `git diff HEAD~1`, the slice as `git diff HEAD~2`
- `git write-tree`: eaf506357dc05004324fab0a863282a0d6e71450, the same before and after the pass
- Pinned wgpu: `=30.0.1`. The fix round adds no wgpu call. `Queue::write_texture` and `TexelCopyBufferLayout` were checked against wgpu-30.0.1 source in pass 1 and are unchanged
- Author: the implementer of the fix round. Reviewer: independent, not the implementer and not the pass 1 reviewer's process. No commit
- Coordinator rulings applied: the placeholder is inside the route's accepted range (Tabled `first`, otherwise 0.0), the tier C post-pass reuses the raster's own mapping with before and after timings recorded, a stack upload rewrites the all-present mask only when the slot's mask is not already all-present

## Counts

F-203 slice B pass 2: 2 defects, 1 smell, 2 nitpicks. Verdict: NOT CLEAN.

## Commands and exits

All with `CARGO_TARGET_DIR=/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/target-f203r`, executed now on this host's Metal adapter (tier A).

| Command | Exit | Result |
|---------|------|--------|
| `cargo test -p ocelli-render` | 0 | 273 passed, 0 failed, 139 ignored |
| `cargo test -p ocelli-render -- --ignored --test-threads=1` | 0 | 139 passed, 0 failed |
| `cargo test -p ocelli-render --test background -- --ignored --test-threads=1 --nocapture` | 0 | 7 passed, no "resolved tier C" line, so every GPU row ran on a device |
| `cargo clippy -p ocelli-render --all-targets -- -D warnings` | 0 | clean |
| `cargo check -p ocelli-render --target wasm32-unknown-unknown` | 0 | clean |
| `cargo check -p ocelli-wasm --target wasm32-unknown-unknown` | 0 | clean |
| `cargo fmt --check -p ocelli-render` | 0 | clean |
| `bin/ocelli.sh gate docs` | 0 | ALL GREEN |
| `bin/ocelli.sh gate device` | 0 | ALL GREEN |
| `bin/ocelli.sh gate prose` | 0 | ALL GREEN |

## Disposition of pass 1 findings

| Pass 1 | Disposition | Evidence |
|--------|-------------|----------|
| D-1 Tabled route refuses a masked plane whole | CLOSED | `absent_placeholder` (ortho.rs:61 to 70) gives the container's `first`, `show_ortho` reads the registered route (graph.rs:4283 to 4290). Reproduced `Tabled { first: 100, count: 50 }` on the adapter: HEAD `Ok(())`, uploads 1, frame `expected(255)`. With the placeholder forced back to 0.0 the same row prints `Err(Upload(SampleOutsideTable))`, uploads 0. Unmasked, the placeholder 100 would read modality -824 and byte 85 (PS3.3 C.11.2.1.2.1, -825 < -824 <= -822), so the corner 0 is the mask's |
| D-2 `set_voi` order unpinned | CLOSED | The normal row now registers the identity pair (background.rs:280). `set_voi` moved after `show_ortho`: RED at background.rs:305. Deleted: RED at background.rs:304 |
| D-3 tier C copy-time index | CLOSED | New row `tier_c_mask_follows_the_raster_mapping_under_a_view_with_spacing`. `row * source[0] + column` in place of the raster mapping: RED at background.rs:834 |
| D-4 two stale sentences | CLOSED for both named sentences (volumes.md:357 to 359, more.html:382 to 388). The same false claim survives in the rustdoc of the method itself, filed as D-2 below |
| S-1 all-present restore untested | CLOSED | New row `a_stack_upload_after_a_masked_plane_restores_the_all_present_mask`. Restore skipped: RED at background.rs:696. Flag forced true after a partial mask: RED at the same line |
| S-2 placeholder pinned only in prose | CLOSED | New host row `mask_uploads_the_route_placeholder_at_absent_texels`. Tabled placeholder 0.0: RED ortho.rs:137 and GPU background.rs:627. `first + 1`: RED ortho.rs:137. PreApplied placeholder 5000.0: RED ortho.rs:155 |
| S-3 per-pixel inverse map | CLOSED in code. The map is built once (ortho.rs:244) and the pass is skipped with no absent texel (ortho.rs:233). The recorded "before" figures do not reproduce, filed as D-1 below |
| N-1 linear-branch mask checks | CLOSED | Checks removed with a comment. Both directions of the claim hold: `show_ortho` refuses linear (graph.rs:4275), and removing `set_stack_interpolation`'s orthographic refusal goes RED at tests/ortho.rs:566 |
| N-2 slot doc and error name | CLOSED | graph.rs:1227 to 1230 and 2327 to 2331 now say what the code does |
| N-3 unconditional all-present rewrite | CLOSED | `mask_all_present` (graph.rs:1235), set true at both mask creations (2366, 3492), recomputed after `Some` (3542), consulted for `None` (3545) |

## Item 2, the recorded timings

Harness: a temporary release test, 512 by 512 plane of `Present(100.5)` with one absent texel, `CpuRaster::open(1024.0, 1024.0, 1.0)`, `View::new()`, `RasterQuality::Interacting`, mean of five draws, three rounds, cold and with one warm-up draw. The "before" column swaps in the HEAD~1 `cpu.rs`, `ortho.rs` and `graph.rs`. All restored with cmp afterwards.

| Case | Recorded | Measured HEAD~1 (3 rounds) | Measured HEAD (3 rounds) |
|------|----------|----------------------------|--------------------------|
| Refuse, before | 48.0 ms | 30.1 to 30.6 ms | |
| Mask, before | 138.0 ms | 98.5 to 100.5 ms | |
| Refuse, after | 31.3 ms | | 30.5 to 31.6 ms |
| Mask, after | 62.9 ms | | 59.9 to 63.6 ms |
| Mask, no texel absent, after | not recorded | 98.2 to 99.0 ms | 30.8 to 31.6 ms |

Run-to-run noise is about 3 percent. The two "after" figures reproduce. The two "before" figures do not.

## Item 3, a stale partial mask

No path found. Checked by reading and by the mutation rows:

- Oblique then stack upload at a different extent: `replace_stored` creates a new all-present mask and sets the flag true (graph.rs:3470 to 3492) before `write_slot`, so the skipped rewrite is correct.
- Oblique then stack upload at the same extent: the flag is false after a partial mask, the rewrite runs, pinned by the S-1 row.
- A refused masked upload (`SampleOutsideTable`, `WrongLength`): `route_upload_decision` and the length checks run before any write, so the mask and the flag stay paired.
- `write_presence_mask` returns its only errors before `write_texture`, so the flag is never updated past a failed write.
- Device loss: `install_recovered` drops every slot (graph.rs:4747), `rebind` and `rebind_stored` rebuild through `create_gpu_slot` with a fresh all-present mask and the flag true.
- A colour table change rebinds group 1 with the slot's current `mask_view` (graph.rs:3148), so the mask is carried, not reset.
- Each slot owns its mask, so no viewport sees another's.

## Findings

### D-1 Defect. The recorded "before" timings do not reproduce, and they claim a Refuse speed-up the change cannot cause

- Where: crates/ocelli-render/src/ortho.rs:240 to 243, docs/lld/volumes.md:250 to 254
- What: both record "before the map was hoisted, Refuse 48.0 ms and Mask 138.0 ms per draw". Measured on this host with the same shape, the HEAD~1 sources give Refuse 30.1 to 30.6 ms and Mask 98.5 to 100.5 ms. The fix round does not touch the Refuse path: `Background::Refuse` returns at ortho.rs:230 before the post-pass on both trees, and HEAD~1 measures the same 30 ms as HEAD. A recorded drop from 48.0 to 31.3 ms reads as a gain that does not exist.
- Why it is wrong: microscope section 3, a factual sentence is checkable, and the coordinator's ruling required the before and after timings measured and recorded.
- Smallest fix: record before and after from one harness on one host in one session, or keep only the after figures with the mechanism ("the Mask overhead over Refuse fell from about 69 ms to about 30 ms"). Delete the 48.0 rather than explain it.

### D-2 Defect. `show_ortho`'s rustdoc headline still says it uploads one complete plane

- Where: crates/ocelli-render/src/graph.rs:4248, "Upload one complete orthographic plane through the stack texture."
- What: under `Background::Mask` the method uploads a plane with absent texels, as its own body text at 4257 to 4261 says. The line predates the slice (graph.rs:4125 on HEAD~2) and the slice made it false. It is the same claim pass 1 D-4 fixed at volumes.md:347.
- Consumers: anyone reading the public rustdoc of `RenderGraph::show_ortho`.
- Smallest fix: "Upload one orthographic plane through the stack texture."

### S-1 Smell. The unpadded presence-mask branch is executed by no test, and its mutation draws white at absent texels

- Where: crates/ocelli-render/src/graph.rs:5998 to 6000, `Some(mask) if bytes_per_row == columns`, taken whenever the plane width is a multiple of 256, which a 256 or 512 wide oblique reaches.
- Trigger: mutation N7 writes `vec![255; mask.len()]` instead of `mask` in that branch.
- Result: 0 of 412 tests fail across `--include-ignored`. Every masked fixture is 3 wide and takes the padded branch. A temporary 256 by 2 row (inverted window, absent texels 0 and 300) gives `[0, 0, 0, 255]` at both on HEAD and `[255, 255, 255, 255]` under N7, a quietly wrong pixel.
- Smallest regression: one `gate gpu` row with a 256 wide masked plane under the inverted window, asserting byte 0 at an absent texel and 85 beside it. The readback helper must take the row pitch from the width, since `read_bytes` hard-codes 256 bytes per row.

### Nitpicks

- N-1 tests/background.rs:287 to 290 carry the same two-line comment twice, the anchor-survives-its-insertion pattern microscope.md warns about.
- N-2 Mutation M7b, swapping `source` and `target` in `source_texel_on` (ortho.rs:250), survives the suite because every tier C fixture has a source extent equal to the device extent. The failure is loud, not quiet: at 512 into 1024 it returns `Err(Raster(Extent))`, but only after `raster_into` has already written `out`. A tier C row with a source smaller than the canvas would pin both the extents and the partial-write behaviour.

## Mutation table

All on the HEAD tree, restored with cp and checked with cmp. Each run is the named test targets with `--no-fail-fast`.

| # | Mutation | File | Result |
|---|----------|------|--------|
| M3a | Tabled placeholder becomes 0.0 | src/ortho.rs | RED, ortho.rs:137 and background.rs:627 (`SampleOutsideTable`) |
| M3b | PreApplied placeholder becomes 5000.0 | src/ortho.rs | RED, ortho.rs:155 |
| M3c | Tabled placeholder becomes `first + 1` | src/ortho.rs | RED, ortho.rs:137 |
| M4 | `set_voi` moved after `show_ortho`, normal row | tests/background.rs | RED, background.rs:305 |
| M4b | `set_voi` deleted, normal row | tests/background.rs | RED, background.rs:304 |
| M7 | Tier C post-pass uses `row * source[0] + column` | src/ortho.rs | RED, background.rs:834 |
| M7b | `source` and `target` swapped in `source_texel_on` | src/ortho.rs | SURVIVES (N-2), loud at 512 into 1024 |
| M8 | `write_slot` skips the all-present restore | src/graph.rs | RED, background.rs:696 |
| M8b | flag set true after any `Some` mask | src/graph.rs | RED, background.rs:696 |
| N1 | `show_ortho` ignores the registered route | src/graph.rs | RED, background.rs:627 |
| N7 | unpadded mask branch writes all-present | src/graph.rs | SURVIVES (S-1), 0 of 412 fail |
| N8 | `set_stack_interpolation` linear refusal removed | src/graph.rs | RED, tests/ortho.rs:566 |

A first scripted attempt at M4 and M4b used a bash pattern substitution that did not apply and reported a pass. It was discarded and redone with an asserted Python edit, which is the row above. Temporary test additions (the Tabled `{:?}` print, the 256 wide row, the timing harness) were added to copies, run and removed. `git status --short` is empty and `git diff --quiet HEAD` exits 0.

## Verified clean

- The Tabled placeholder arithmetic: `container_value(i64::from(first))` is exact for every `first` `check_container` accepts, and `first` is a whole integer inside `[first, first + count)`, so the raw route accepts it.
- The flag's lifecycle across creation, resize, masked upload, unmasked upload, refusal and recovery (item 3).
- The tier C skip at ortho.rs:233 keeps bytes identical: the post-pass writes only where `present` is 0.
- The spaced-view fixture's expected frame follows the raster's own map and separates it from a copy-time index (M7).
- The prose in viewport.md:283 to 285, volumes.md:229 to 254 apart from D-1, and more.html:382 to 388 against the code. README.md and use.html have no sentence on the changed API. `present_plane`'s new `route` argument has no caller outside ocelli-render.

## Limitations and handoff

Tier B on a WebGL2 or GL adapter, the wasm32 runtime, and the ocelli-wasm worker consumers were not exercised. The timing harness is this reviewer's, not the implementer's, and both trees were measured in one session on one host. Next owner: the implementer, for D-1, D-2 and S-1, then a pass 3.
