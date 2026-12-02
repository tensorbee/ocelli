F-253 cursor slab pass 2: 0 defects, 0 smells, 0 nitpicks.

Reviewed tree: `7e2bf1a6` (`git diff HEAD^ HEAD`, `crates/ocelli-wasm/src/volume.rs` only,
87 insertions, 8 deletions), against `.claude/reviews/F-253-cursor-slab-pass-1.md`'s
S1, S2 and N1. The implementer's report is the tail of
`.claude/scratch/glm/t-253ah/log.txt`.

## S1, a coronal slab on the 4 by 9 grid

Resolved. The new row `the_cursor_on_a_coronal_slab_answers_inside_a_4_by_9_grid`
stages the same fixture (series 93), drives the axial plane at k = 2 through the real
plane leg, admits a coronal slab at index 1 with thickness 1.0, and reads the cursor at
pixel (1, 5).

Hand value, PS3.3 C.7.6.2.1.1, Equation C.7.6.2.1-1 with Table C.7-10. Pixel Spacing
`0.5\1.0` is a row spacing of 0.5 along y and a column spacing of 1.0 along x, IOP
`1\0\0\0\1\0` and IPP `(0, 0, k)`, so voxel (i, j, k) is at (1.0 i, 0.5 j, 1.0 k). The
coronal still frame at index 1 is y = 0.5. In LPS the coronal display's right is +x and
its down is -z, so the grid is 4 columns along +x and 9 rows along -z from k = 8. Pixel
(1, 5) is at (1.0, 0.5, 8 - 5) = (1.0, 0.5, 3.0), and its pixel centre on the page is
(1.5, 5.5). The row asserts exactly these, plus stamp mode 3, index 1, status kept and
`outside` 0. Every sentence in the row's comment checks out.

Mutation: `cursor_hold`'s slab `width` and `height` swapped. The new row goes red at
the record-length assert (left 32, the `no-sample` refusal record) and nothing else
fails, which matches pass 1's prediction.

## S2, the plane leg through the real host path

Resolved. The new helper `draw_plane_leg` calls `prepare_plane_draw` and then
`commit_plane_drawn` with `prep.cell_index`, `prep.request`, `prep.cell_plane`,
`prep.facts`, `drew` false and draw 0. This matches the worker's own success arm at
`volume.rs:2947`, apart from `drew`. All three slab cursor rows use it. The comments
are accurate. On the host, the `None` arm (`glue::show_plane`) is
`unreachable!` without wasm32, so the only part left out is the GPU half. `drew` false
skips just the `report_drawn` push, which needs a record from the graph tick.
`held_named_plane_state` is unchanged and remains only for the camera row, as its doc
says.

I re-ran pass 1's mutations against the new rows. Each was restored with
`git checkout -- crates/ocelli-wasm/src/volume.rs`:

| Mutation | Result |
|---|---|
| the source (`cursor`) reads `held` only | 3 slab rows red |
| `cursor_target` reads `held` only | 3 slab rows red |
| the centre plane built from `named_plane` at `index - 1`, with the frame and patient cosines unchanged | 3 slab rows red, nothing else |
| the refusal arm of `slab_draw` writes the requested mode and index into the held slab | `a_refused_slab_leaves_the_cursor_on_the_geometry_the_cell_holds` red |
| `cursor_hold` slab width and height swapped | the new coronal row red |

## N1, the export doc

Resolved. The doc on `volume_cursor_cell` now reads "the patient point of the cell's
held plane pixel, or on a slab cell the slab's centre plane's pixel", which matches
`cursor_hold`.

## Scope, casts, unsafe

Nothing else changed. The diff is the export doc, two comment and helper-call swaps,
the new row and the new test helper. It adds no `as` cast and no `unsafe`.

## Commands, each exit 0

CARGO_TARGET_DIR was `/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/target-f253`.

| Command | Result |
|---|---|
| `cargo test -p ocelli-wasm --no-default-features --features volume-worker` | 0, 238 passed, 21 ignored |
| `cargo clippy -p ocelli-wasm --no-default-features --features volume-worker --all-targets -- -D warnings` | 0 |
| `cargo clippy --target wasm32-unknown-unknown -p ocelli-wasm --no-default-features --features volume-worker --no-deps -- -D warnings` | 0 |
| `bin/ocelli.sh fmt` | 0 |
| `python3 scripts/prose_check.py` | 0 |

The tree is clean against `HEAD` apart from this report. There is no `target/` at the
worktree root.
