# F-203 slice B, microscope pass 3

- Story: F-203 slice B, ocelli-render background mode and presence mask
- Worktree: ocelli-wt/f203r
- HEAD: cebccb10 (fix round 2), parent bed14d19 (fix round 1), slice 349da741
- Reviewed: the fix round as `git diff HEAD~1`, read against the slice
- `git write-tree`: 9dd4833b9d87050050bc09732766667524767c9e, the same before and after the pass, taken before this record was written
- Pinned wgpu: `=30.0.1`. The fix round adds no wgpu call in `src`. The test helper's `TexelCopyBufferLayout` with a computed `bytes_per_row` is the same struct pass 1 checked
- Author: the implementer of fix round 2. Reviewer: independent, not the implementer and not the pass 1 or pass 2 reviewer. No commit, no edit to the reviewed tree
- Host: rustc 1.97.1, this host's Metal adapter (tier A). Every GPU row ran on a device, no "resolved tier C" line printed

## Counts

F-203 slice B pass 3: 0 defects, 1 smell, 0 nitpicks. Verdict: NOT CLEAN.

## Commands and exits

All executed now, with `CARGO_TARGET_DIR=/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/target-f203r`.

| Command | Exit | Result |
|---------|------|--------|
| `cargo test -p ocelli-render` | 0 | 274 passed, 0 failed, 140 ignored |
| `cargo test -p ocelli-render -- --ignored --test-threads=1` | 0 | 140 passed, 0 failed |
| `cargo test -p ocelli-render --test background -- --include-ignored --test-threads=1 --nocapture` | 0 | 11 passed, no tier C line |
| `cargo clippy -p ocelli-render --all-targets -- -D warnings` | 0 | clean |
| `rustfmt --edition 2024 --check` on src/graph.rs, src/ortho.rs, tests/background.rs | 0 | clean |
| `bin/ocelli.sh gate docs` | 0 | ALL GREEN |
| `bin/ocelli.sh gate device` | 0 | ALL GREEN |
| `bin/ocelli.sh gate prose` | 0 | ALL GREEN |

## Disposition of pass 2 findings

| Pass 2 | Disposition | Evidence |
|--------|-------------|----------|
| D-1 unreproducible "before" timings | CLOSED | Both sentences (ortho.rs:238 to 242, volumes.md:249 to 253) now carry only the after figures, Refuse 31.3 ms and Mask 62.9 ms, which pass 2 reproduced at 30.5 to 31.6 ms and 59.9 to 63.6 ms. A grep for `48.0 ms`, `138.0` and `before the map` over ocelli-render, docs/lld, the folder viewer pages and README.md finds nothing. The only numbers with units on added lines are those two pre-existing figures, so no new unmeasured number was added |
| D-2 `show_ortho` rustdoc headline | CLOSED | graph.rs:4248 reads "Upload one orthographic plane through the stack texture." No "complete plane" claim about `show_ortho` remains in ocelli-render or docs/lld |
| S-1 unpadded mask branch untested | CLOSED | New row `a_masked_plane_with_unpadded_mask_rows_draws_byte_zero_at_an_absent_texel`, 256 by 2, absent texels 0 and 300. Mutation S1 below goes RED at background.rs:444, 413 passed and 1 failed of 414 |
| N-1 duplicated comment | CLOSED | The second copy at background.rs:289 to 290 is gone, one copy remains |
| N-2 source and target swap survives | CLOSED | New row `tier_c_mask_draws_byte_zero_when_the_source_is_smaller_than_the_canvas`, 3 by 3 into 6 by 6. Mutation N2 below goes RED at background.rs:1009, the `presented.is_ok()` assertion, so the loud `Err(Raster(Extent))` is now pinned |

## Mutation table

Applied on a scratch copy of HEAD (`git archive HEAD` into rev-f203b3/copy), never on the worktree. Each mutation was applied by an asserted Python edit (anchor count 1, new text present), run as `cargo test -p ocelli-render --no-fail-fast -- --include-ignored --test-threads=1`, then restored with cp and checked with cmp.

| # | Mutation | File | Result |
|---|----------|------|--------|
| S1 | unpadded mask branch uploads `vec![255; mask.len()]` | src/graph.rs:5999 | RED, background.rs:444, 1 of 414 fail |
| N2 | `source` and `target` swapped in the `source_texel_on` call | src/ortho.rs:249 | RED, background.rs:1009, 1 of 414 fail |
| X1 | post-pass stride from `target[1]` in place of `target[0]` | src/ortho.rs:244 | SURVIVES, 0 of 414 fail (S-1 below) |
| X2 | `[row, column]` in place of `[column, row]` in the `source_texel_on` call | src/ortho.rs:249 | RED, background.rs:927, 1 of 414 fail |

## Findings

### S-1 Smell. The tier C post-pass stride survives a height for width swap, and the mutation draws quietly wrong pixels on a non-square canvas

- Where: crates/ocelli-render/src/ortho.rs:244, `let stride = usize::try_from(target[0]).unwrap_or(0);`, the row pitch of the background pass F-203 slice B added
- Trigger: mutation X1, `target[1]` for `target[0]`. Every tier C Mask fixture opens a square canvas (3 by 3 and 6 by 6 in tests/background.rs), so width equals height and the suite cannot tell the two apart. 0 of 414 tests fail
- Result: a temporary row on the scratch copy, the 3 by 3 corner plane into `CpuRaster::open(6.0, 3.0, 1.0)` under `View::new()` and the inverted presentation, reads `[[0, 85, 0, 0, 0, 0], [85, 85, 85, 0, 0, 0], [0, 85, 0, 0, 0, 0]]` on HEAD, the frame PS3.3 C.11.2.1.2.1 and C.7.6.3.1.2 give. Under X1 it reads `[[0, 85, 0, 0, 0, 0], [0, 85, 0, 0, 0, 0], [255, 85, 255, 0, 0, 0]]`: two present texels drawn 0 and two absent corners drawn the placeholder's own byte 255
- Why it matters: the code is correct today, but a real viewport canvas is almost never square, and the one regression this pass found that survives the suite produces exactly the quietly wrong pixel CLAUDE.md names. Microscope section 2 asks that a test fail when the code is wrong
- Consumers: every tier C `present_cpu_plane` caller with `Background::Mask` and an absent texel
- Smallest regression: one tier C row on a non-square canvas, for example the existing `plane()` into a 6 by 3 canvas under the inverted presentation, asserting the frame above. The temporary row was removed and the copy restored with cmp

## Verified clean

- The new GPU row's expected frame is derived from the specification, not from output. Modality 100.5 x 2 - 1024 = -823. LINEAR at c -823, w 4 gives the interval (-825, -822] and ((0.5 / 3) + 0.5) x 255 = 170 at -823 (PS3.3 C.11.2.1.2.1), and MONOCHROME1 maps it to 85 (C.7.6.3.1.2). The PreApplied placeholder 0.0 reads -1024, byte 0, inverted 255, so only the mask gives 0 at an absent texel
- `wide_plane` reaches the unpadded branch: 256 columns of one byte make `bytes_per_row` equal `columns` at graph.rs:5965 to 5998, proved by S1 going red. Absent texel 300 sits on row 1, so a row offset error in that branch is visible too
- The readback helper's pitch, width x 4 rounded up to 256, is wgpu's copy alignment, and the 3 wide rows keep their 256 pitch, so the existing rows read the same bytes as before
- `wide_expected`'s doc, texel 300 is row 1 column 44, is 300 - 256 = 44
- The smaller-source row's margin claim is executed: `out` starts at byte 9 and the assertion requires opaque black past column 2 and row 2
- Item 3 of pass 2 (a stale partial mask) was not re-opened, because the fix round touches no mask lifecycle code in src
- README.md, use.html and more.html carry no sentence on the changed lines

## Limitations and handoff

Tier B on a WebGL2 or GL adapter, the wasm32 runtime and the ocelli-wasm worker consumers were not exercised. Timings were not re-measured, since the fix round only deleted figures. The scratch copy and logs remain in rev-f203b3. Next owner: the implementer, for S-1, then a pass 4.
