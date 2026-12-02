F-253 cursor slab pass 1: 0 defects, 2 smells, 1 nitpicks.

Reviewed tree: `f463fb9e` (`git diff HEAD^ HEAD`), against
`.claude/reviews/F-253-merge-s49-pass-1.md` and "Lead rulings after the
sprint merge review, 2026-12-02" at the end of `.claude/plans/F-253-design.md`.
The implementer's report is the tail of `.claude/scratch/glm/t-253af/log.txt`.

## D1, the cursor on a slab cell

The fix follows the ruling. `resolve_slab` returns the slab's centre plane
(`ResolvedSlab.centre`). For a named request that is the same `named_plane`
geometry `resolve_plane` builds, and for an oblique it is the oblique geometry
the slab frame is built from. `slab_draw` writes it into `CellSlab.centre` only
in the commit after a successful admission and draw. `cursor_hold` is the one
place that chooses between slab and plane, and both `cursor` (the cell source)
and `cursor_target` read through it. No new refusal code was added. The plane
commit clears `cell.slab`, so the cursor falls back to `held` after a plane
draw. The re-show path re-admits the same request and leaves `centre` as it
was, which is correct. `named_slab_frame` and `named_plane` take their width,
height and origin index from the same `named_axes` and `named_origin_index`,
so the centre geometry and the slab grid agree.

Hand values, PS3.3 C.7.6.2.1.1, Equation C.7.6.2.1-1, Table C.7-10. Pixel
Spacing `0.5\1.0` means a row spacing of 0.5 and a column spacing of 1.0, with
IOP `1\0\0\0\1\0`. Pixel (column 1, row 2) on slice 5 is (0, 0, 5) +
1 * 1.0 * (1, 0, 0) + 2 * 0.5 * (0, 1, 0) = (1.0, 1.0, 5.0), and the page
point is (1.5, 2.5). Both rows agree.

I drove a slab at a different mode on the same fixture with a scratch row. The
cell held an axial plane at k = 2 through the real worker plane path
(`prepare_plane_draw`, then `commit_plane_drawn`), then took a coronal slab at
index 1 with thickness 1.0. In LPS, display right is +x and display down is
-z, so coronal pixel (1, 2) at y = 0.5 sits at (1.0, 0.5, 8 - 2) =
(1.0, 0.5, 6.0). The cursor answered (1.0, 0.5, 6.0), stamp mode 3, index 1,
status kept, page (1.5, 2.5). An axial slab refused afterwards at thickness
40 (code 66) left the answer on the coronal slab. The probe on the slab cell
still answered its 32-byte refusal record, and a later axial plane at k = 3
moved the cursor back to (1.0, 1.0, 3.0), mode 1, index 3.

Mutations, each restored with `git checkout` of `volume.rs`:

| Mutation | Result |
|---|---|
| `cursor_target` reads `held` only, the source reads the slab | both new rows red |
| the source reads `held` only, `cursor_target` reads the slab | both new rows red |
| centre built from `named_plane` at `index - 1` | both new rows red |
| the refusal arm of `slab_draw` writes the requested mode and index into the held slab | `a_refused_slab_leaves_...` red |
| `cursor_hold` width and height swapped | **survives the whole suite**, see S1 |

F-252's surface is unchanged. The probe's `slab-probe` refusal, `cursor_held_index`
and the point (stack) source were not modified. All of F-252's cursor rows pass,
and so do `cursor.mjs` and `mpr.mjs`.

## The plane leg stand-in, and whether it leaves the red untested

It does not leave the ruling's red untested. `held_named_plane_state` fills
`held` through `resolve_plane`, the same function `prepare_plane_draw` calls,
so the earlier plane the mutated cursor would read really is at k = 2. Every
mutation above that makes the cursor read that plane goes red. The cost is the
wording and the precedent, which S2 covers.

## S1 (Rust uniqueness row)

This is resolved. `push_outer_code` and `push_inner_code` match with no
wildcard. Removing the `SlabNormal` arm gives `E0004: non-exhaustive patterns`.
Changing `SlabProbe` to 66 turns the row red with "every other code ... is
distinct". The level lump's code 28 is still counted at exactly 5. The token
list that drives the helpers is still separate from the match, so a variant
that gets an arm but no token would compile and go unchecked. The helper's
doc states that limit plainly. Rust cannot enumerate an enum's variants at
runtime without a macro, so I accept it.

## Nitpicks from the merge review

Both are fixed. The vitest comment now wraps at the width of the lines around
it, and the header lists `59 cursor-uid-too-long` beside 60 to 67.

## Casts and unsafe

The diff adds no `as` cast and no `unsafe`.

## Findings

### S1. The rows pin neither the mode leg the ruling names nor the extent the cursor reads

The ruling says "a slab draw at a new index or mode moves the geometry the
cursor reads in step". Both rows move only the index: axial k = 2, then axial
k = 5. The fixture is 4 by 4 axial, which is square, so `cursor_hold`'s
`width` and `height` (the source bounds check and the target's `outside` flag)
are unpinned. Swapping them passes all 237 host rows.

A coronal slab on the same fixture has a 4 by 9 grid and pins both. I drove
this as a scratch row: axial plane at k = 2, coronal slab at index 1 with
thickness 1.0, then the cursor at pixel (1, 5). It answers (1.0, 0.5, 3.0),
because 8 - 5 = 3, with stamp mode 3, index 1, and `outside` 0. With the swap
applied, the call refuses `no-sample` (a 32-byte record) and the row goes red.
Add that row, or one like it, beside the two rows already there.

### S2. The plane leg's justification is inaccurate, and the rows use a stand-in outside its own contract

Each row's comment says "The host cannot run a GPU cell's plane draw ... so
the plane leg stands in the state". Only the GPU half, `draw_plane_order`,
needs a device. The worker half, `prepare_plane_draw` followed by
`commit_plane_drawn(..., drew: false, ...)`, runs on the host without one. My
scratch row drove exactly that and got the same answers.

`held_named_plane_state`'s own doc limits it to the camera row ("drives no
draw, so the stand-in stops there"). It also says the amendment 2 rows drive
the real draw and commit under D4's lead ruling after slice 4 review pass 1,
which is "never state built by hand". The stand-in leaves `cell.base`,
`cell.facts` and `needs_chain` where the real commit would set them. None of
those affect the cursor today, but the row would not notice if they started
to.

Drive the plane leg through `prepare_plane_draw` and `commit_plane_drawn`,
which is what `draw_and_commit_plane` does without its GPU half, and correct
the comments.

### N1. The cursor export's doc still names only the held plane

`volume_cursor_cell` (`volume.rs:6530`) says "the patient point of the
cell's held plane pixel". On a slab cell it is now the slab's centre plane.
`cursor`'s own doc and `CursorTargetRecord.stamp` were updated, and this one
was missed.

## Commands, each exit 0

CARGO_TARGET_DIR was `/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/target-f253`.

| Command | Result |
|---|---|
| `cargo test -p ocelli-wasm --no-default-features --features volume-worker` | 0, 237 passed, 21 ignored |
| same `--lib -- --ignored --test-threads=1` | 0, 21 passed |
| host clippy `--no-default-features --features volume-worker --all-targets -- -D warnings`, and the same with default features | 0 each |
| wasm32 clippy `--target wasm32-unknown-unknown --no-default-features --features volume-worker --no-deps -- -D warnings` | 0 |
| `bin/ocelli.sh fmt` | 0 |
| `bin/ocelli.sh wasm`, `bin/ocelli.sh wasm-volume` | 0 each |
| `python3 scripts/pin_and_size_check.py --with-size` | 0, volume 4,408,481 bytes against ceiling 4,583,005 |
| `env -u NODE_OPTIONS npx vitest run examples/folder-viewer` | 0, 12 files, 708 tests |
| `cursor.mjs`, `mpr.mjs` (with-timeout 1200) | 0 each, the mpr viewer (pid 46831) gone afterwards |
| `python3 scripts/prose_check.py` | 0 |

The tree is clean against `HEAD` apart from this report. There is no `target/`
at the worktree root.
