# F-203 slice B, microscope pass 4

- Story: F-203 slice B, ocelli-render background mode and presence mask
- Worktree: ocelli-wt/f203r
- HEAD: 9f480aa3 (fix round 3), parents cebccb10 (fix round 2), bed14d19 (fix round 1), slice 349da741, base 0ee199ad
- Reviewed: the whole slice as `git diff 0ee199ad...HEAD`, with the fix round read as `git show 9f480aa3`
- `git write-tree`: 9a9f248281f8696cd74b097349240f77a5f864c4, taken with a clean tree after the mutation was restored and before this record was written
- Pinned wgpu: `=30.0.1`. The fix round adds no wgpu call. The slice's calls (`create_texture` with `R8Unorm`, `queue.write_texture` with `TexelCopyTextureInfo` and `TexelCopyBufferLayout`, a third `texture_binding` entry and `BindGroupEntry`) are the ones pass 1 checked
- Author: the implementer of fix round 3. Reviewer: independent, not the implementer and not a reviewer of passes 1 to 3. No commit, no edit to the reviewed tree apart from the one mutation below, restored with `git checkout`
- Host: this host's Metal adapter (tier A). Every GPU row ran on a device

## Counts

F-203 slice B pass 4: 0 defects, 0 smells, 2 nitpicks. Verdict: CLEAN.

## Commands and exits

All executed now, with `CARGO_TARGET_DIR=/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/target-f203r`.

| Command | Exit | Result |
|---------|------|--------|
| `cargo test -p ocelli-render` | 0 | 275 passed, 0 failed, 140 ignored. One more passing row than pass 3's 274, the new non-square row |
| `cargo test -p ocelli-render --test background -- --ignored --test-threads=1` | 0 | 8 passed, every GPU row the slice added |
| `cargo test -p ocelli-render --test ortho -- --ignored --test-threads=1` | 0 | 4 passed, the GPU rows the slice changed to pass `Background::Refuse` |
| `cargo test -p ocelli-render --test oblique -- --ignored --test-threads=1` | 0 | 0 ignored rows in the file, nothing to run |
| `cargo clippy -p ocelli-render --all-targets -- -D warnings` | 0 | clean |
| `rustfmt --check --edition 2024` on every changed .rs file | 0 | clean |
| `cargo check -p ocelli-render --target wasm32-unknown-unknown` | 0 | clean |
| `python3 scripts/prose_check.py` | 0 | voice rules clean over 2033 files |

## Disposition of pass 3 findings

| Pass 3 | Disposition | Evidence |
|--------|-------------|----------|
| S-1 tier C post-pass stride survives a height for width swap | CLOSED | New row `tier_c_mask_draws_byte_zero_on_a_non_square_canvas`, a 6 by 3 canvas. Mutation X1 below goes RED at background.rs:1102, and it is the only failing row in the crate |

## Mutation table

Applied in the worktree with an anchored `sed` (anchor count 1 confirmed first), run as `cargo test -p ocelli-render --no-fail-fast`, then restored with `git checkout -- crates/ocelli-render/src/ortho.rs` and `git diff --quiet` confirmed clean.

| # | Mutation | File | Result |
|---|----------|------|--------|
| X1 | post-pass stride from `target[1]` in place of `target[0]` | src/ortho.rs:244 | RED, background.rs:1102, 3 passed and 1 failed in `--test background`, every other test binary green |

## Hand derivation of the new row's expected frame

Derived from the plan's AC7 values and the cited sections, not from the code or its output.

- Modality stage, slope 2 and intercept -1024: stored 100.5 gives 100.5 x 2 - 1024 = 201 - 1024 = -823.
- PS3.3 C.11.2.1.2.1 LINEAR at c -823, w 4: c - 0.5 = -823.5, w - 1 = 3, so the window floor is -823.5 - 1.5 = -825 and the ceiling -823.5 + 1.5 = -822. -823 lies inside, and y = ((-823 + 823.5) / 3 + 0.5) x 255 = (1/6 + 1/2) x 255 = (2/3) x 255 = 170.
- PS3.3 C.7.6.3.1.2, MONOCHROME1 is the inverse shape, so 255 - 170 = 85 at a present texel.
- The tier C placeholder is 0.0, modality -1024, below the floor -825, so y = 0 and the inverted byte is 255. A substituted sample would read 255 and only the background pass reads 0.
- Geometry, PS3.3 C.7.6.2.1.1 index on the texel centre under the identity view: device pixel n has its centre at CSS n + 0.5 (dpr 1), which is index n, so device column and row n map to source texel n while n < 3 and to nothing past it. On 6 by 3 the rows map one to one, columns 0 to 2 map, columns 3 to 5 fall outside the source and are the raster's opaque black.
- Frame: row 0 `[0, 85, 0, 0, 0, 0]`, row 1 `[85, 85, 85, 0, 0, 0]`, row 2 `[0, 85, 0, 0, 0, 0]`, alpha 255 throughout. This is `non_square(85)`.
- Under X1 the stride is 3. Row 0's writes land at 0 and 2, unchanged. Row 2's absent texels (2, 0) and (2, 2) land at 2 x 3 + 0 = 6 and 2 x 3 + 2 = 8, device (0, 1) and (2, 1), so row 1 reads `[0, 85, 0, ...]` and row 2's corners keep the placeholder's 255. The assertion separates the two, as observed.

## Findings

### N-1 Nitpick. The new row attributes the modality arithmetic to the VOI section

- Where: crates/ocelli-render/tests/background.rs:1072 to 1076, "PS3.3 C.11.2.1.2.1: the staged modality value 100.5 * 2 - 1024 = -823 sits in the LINEAR interval"
- The colon puts the rescale under C.11.2.1.2.1, which is the VOI LINEAR function. The rescale is the Modality LUT module, PS3.3 C.11.1 (Rescale Slope and Intercept). The arithmetic is right and the VOI half of the sentence is correctly cited, and the file header at background.rs:7 to 9 carries the same uncited rescale, so this is a citation tidy and not a wrong value

### N-2 Nitpick. more.html says the route's placeholder on tier C, which holds no route

- Where: examples/folder-viewer/src/more.html, the tiers paragraph, "Under `Background::Mask` an absent texel carries the route's placeholder value and a presence mask"
- The sentence precedes the per-tier split, so it reads as covering tier C. Tier C has no `StoredRoute` and uses the constant `MASK_PLACEHOLDER` 0.0 (ortho.rs:196 to 199, "Tier C holds no device route, so the placeholder is the constant"). The value is never drawn on either path, so no pixel claim is false, only the attribution. `docs/lld/volumes.md` and `feature-availability.md` already say "the placeholder value" for tier C

## Verified clean

- Whole-slice cast and rounding audit: no `as` cast and no `round`, `floor`, `ceil` or `trunc` on any added Rust line. Every integer conversion is `try_from` with `unwrap_or`, or `?` onto a named error. The mask shader threshold is `textureLoad(presence_tex, texel, 0).r < 0.5` on `R8Unorm`, where 0 reads 0.0 and 255 reads 1.0, and only 0 and 255 are ever written
- The tier C post-pass uses the raster's own mapping, not a second one: `source_texel_on` calls `texel`, which runs the same `css_of` and `sample_at` that `shade` uses for the draw, and the post-pass row pitch `target[0]` matches `pixel_index(x, y, target[0])` in `shade`. `present_cpu_plane` passes `target = raster.device()` for both qualities, so the `Interacting` path draws the full device extent there and the two loops cover the same pixels
- The post-pass errors are unreachable after a successful draw: `source_texel_map` is the same `index_map` that `raster_into` already accepted, and `source_texel_on`'s `Extent` cannot fire inside the loop bounds
- Tiers. A and B: `present_plane` uploads placeholder plus mask under `Mask`, refuses `PlaneIncomplete` under `Refuse`, and the one stack fragment applies the mask after the LUT on both. C: `present_plane` still returns `TierCUnavailable` before reading the image, and `present_cpu_plane` answers `Mask` with the post-pass. No tier draws a quietly different frame: the linear branch is unreachable for a masked plane because `show_ortho` refuses linear first and `set_stack_interpolation` refuses linear after an orthographic upload
- Mask lifecycle: a new extent recreates the mask all-present and then writes the plane's mask, a non-orthographic `upload_stored` rewrites all-present only when the flag is false, the slot build and `rebind_stored` both start from an all-present mask, and `rebind_stored` leaves the texture empty for the caller's next upload, so no rebuilt slot can pair old samples with a lost mask. The mask length is checked in `upload_stored_present` before the sample write, so the mask write cannot fail after the samples land
- The Tabled placeholder: `absent_placeholder` returns the container's own `first` through `container_value`, which the content check accepts by construction, a deliberate departure from the plan's literal 0.0 that the plan's own requirement (the exact length check plus the content decision) needs and the `a_masked_plane_uploads_on_a_tabled_route_whose_container_excludes_zero` row pins
- Docs: the added sentences in docs/lld/viewport.md, volumes.md and feature-availability.md, and the more.html snippet, match the code apart from N-2. The two timing figures are the pass 2 reproduced ones and no new unmeasured number was added
- `git status` was clean before this record and is clean apart from it

## Limitations and handoff

Tier B on a WebGL2 or GL adapter, the wasm32 runtime and the ocelli-wasm worker consumers were not exercised. Timings were not re-measured, since the fix round touched no src. Only mutation X1 was run, because the fix round added only a test. Next owner: the lead. The slice is clean on defects and smells, and the two nitpicks may be taken in the slice's close or left.

F-203 slice B pass 4: 0 defects, 0 smells, 2 nitpicks. Verdict: CLEAN.
