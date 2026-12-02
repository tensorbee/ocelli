F-253 merge s49 pass 1: 1 defects, 1 smells, 2 nitpicks.

Reviewed tree: `f48d7a6b`, the merge of `sprint/s49` (`18acc2b3`) into
`work/f-253-glm-s49` (`d0e167c8`). Read `git show HEAD --cc` for the four
conflicted files in full, the base to each parent diff for every file both
sides touched (`bin/ocelli.sh`, `crates/ocelli-volume/src/lib.rs`,
`crates/ocelli-volume/src/ortho.rs`, `crates/ocelli-wasm/src/volume.rs`,
`more.html`, `page-volume.test.ts`, `volume-worker.js`,
`volume-worker.test.ts`, `scripts/pin_and_size_check.py`), and the
resolver's report.

## Conflict regions

Every region keeps both features.

- `ocelli-volume/src/lib.rs` exports: F-253's three slab frame functions and
  s49's `named_hold` and full `sync` list are both present.
- `volume.rs` imports, enum, `code()`, `name()`: `CursorFrameTooLong` and the
  six `Slab*` variants all present, each with its doc comment.
- `volume.rs` worker methods: s49's `cursor` and `cursor_target` are kept
  whole, and F-253's `facts` signature `Option<Vec<u8>>` with the read-time
  maximum is kept. `facts` is defined once, and its one export caller and the
  test callers take the bytes.
- `mapped_request`: s49's `staged_slice` refactor of the inline stack
  mapping is carried into F-253's lifted helper, and it agrees with
  s49's own plane path hunk (base `:2099`). `staged_slice`,
  `stack_position_of_slice`, `cursor_held_index`, `cursor_distance`,
  `mapped_request` and `prepare_plane_draw` are each defined once.
- The tests hunk: s49 contributed four context lines and F-253 4,760. The
  46 dropped lines are all renumbered refusal codes, and the 181 new lines
  are the renumbers plus the uniqueness row. Nothing else was dropped.
- `volume-worker.js`: `REFUSAL_NAMES` holds 59 cursor and 60 to 67 slab, and
  the message-kind sentence names both `slab` and `cursor`. `REQUEST_KEYS`,
  the validation branches and the dispatch chain carry both kinds.
- `volume-worker.test.ts`: the slab rows are renumbered, the s49 cursor pin is
  kept, and the `node:fs` import has precedent in nine other test files under
  the same vitest config.

`ortho.rs` auto-merged cleanly in meaning. s49's `still_axis` became the one
still-axis resolver, and F-253's `named_axes`, the source of the slab frame
constructors, calls it, so the slab frames and the cursor hold read one axis
choice.

## Refusal codes

The cursor's `cursor-uid-too-long` is 59 in Rust `code()` (`volume.rs:413`),
`name()`, the ring-name test (`:11567`), `REFUSAL_NAMES` (`volume-worker.js:337`)
and the vitest pin (`volume-worker.test.ts:1526`). The eight slab codes run
60 to 67 in their old order (thickness, normal, extent, budget, blend,
capacity, incomplete, probe) in `code()`, the vocabulary table row, every
`volume_refusal_code()` assertion, every
`the_maximum_admits_and_a_step_above_refuses` argument, the raw `le_u32(&record, 8)`
read (`:18130`, 67), `refusal_code(&events, 0)` (`:19404`, 63), the doc
comments at `:16382`, `:16399` and `:16438` (63), `REFUSAL_NAMES`, every
vitest `setRefusal` and `code:` row, and the plan (`F-253-design.md:447`
and `:1080`). Grepping for "code(s) 59 to 67", "refuses 6x", "from 59",
"59 to 66" and "slab-*" names next to a number found no stale reference
outside `.claude/reviews/`, which stay as historical records.

## The uniqueness rows

The Rust row's exception is justified. The five variants sharing 28
(`LevelAbsent`, `LevelShape`, `BrickNotReady`, `SliceNotPresent`, `BrickCut`)
are the level lump that `code()`'s own comment names at `volume.rs:363-375`,
a deliberate alias from F-203's naming ruling, and F-253 moved the slab pair
out of it. The row asserts the lump is exactly five and that every other code
is distinct and nonzero. I checked that its lists are complete today: 43
outer variants plus `Volume` against the enum's 44, and 27 `VolumeError`
variants against the crate's 27. The vitest row reads the Map literal out of
the source, which is the right way to catch a duplicate key that a live
`Map` would silently swallow.

## VOLUME_EXPORTS

It lists all 19 `volume_*` wasm exports in the tree, both cursor exports and
the three slab exports among them.

## Findings

### D1. The cursor reads a slab cell's stale plane geometry

This is a silent semantic merge. Neither branch knew about the other.
`cursor` (`volume.rs`, the `CursorSource::Cell` arm) builds the source point
from `cell.held.geometry.pixel_world(column, row)`, and bounds-checks it
against `cell.held.image`. `cursor_target` locates against `held.geometry`
and re-parses `held.stamp` to name the hold's mode and index. F-253's
`slab_draw` commit (`volume.rs:3549-3591`) writes `cell.slab`,
`cell.slab_stamp` and `cell.facts`, and the GPU arm's `report_drawn` moves
`cell.drawn`, but it never touches `cell.held`. Only a `plane` request
updates `held` (`:2991`, `:4182`).

So after a slab at a different index or mode from the last plane, which is
what scrolling with a slab up does, a cursor sourced from that cell answers a
patient point on the old plane. A cursor targeting it computes `Moved` and the
distance against the old index. Both come back as `ok` records, a quietly
wrong position. The probe has this exact case ruled (Q5, `slab-probe`), and
the cursor has no ruling in either plan. F-252's plan (`:809`, `:1298`)
defers slabs to F-253, and F-253's plan never mentions the cursor.

The page cannot reach this yet, because no page code sends `slab` before
F-253's page slice. The worker's message surface can reach it today, though,
and it is the defect class CLAUDE.md names.

The fix needs a ruling. One option is to refuse the cursor on a slab cell
by name, as `slab-probe` does, which would take a new code 68. The other is
to have the slab commit keep `held`'s geometry and stamp in step with the
slab's centre plane. Either way, add a host row that sends a slab at a new
index followed by a cursor and pins the answer, and confirm the mutation
goes red.

### S1. The Rust uniqueness row's enumeration is not exhaustive by construction

`every_refusal_code_the_worker_answers_is_distinct` lists the variants by
hand. The failure it exists for is two features adding variants in parallel,
and a third feature that adds a colliding variant without adding it to
`outer` passes the row. A helper that builds the list through a `match` with
no wildcard (one arm per variant, each pushing a representative) would make a
missing variant a compile error. The same applies to `inner` over
`VolumeError`.

### N1. One comment line breaks the wrap

`volume-worker.test.ts:1527` is 98 columns, against the 75-column wrap of
the lines around it.

### N2. The vitest header's list skips the cursor's code

`volume-worker.test.ts:28-32` lists the pinned vocabulary as "... 40
second-interpolant, and F-253's slab rows 60 to 67". It leaves out F-252's 59,
which the same file pins at `:1526`.

## Commands, each exit 0

CARGO_TARGET_DIR was `/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/target-f253`.

| Command | Result |
|---|---|
| `cargo test -p ocelli-volume` | 0 |
| `cargo test -p ocelli-wasm --no-default-features --features volume-worker` | 0, 235 passed, 21 ignored |
| same `--lib -- --ignored --test-threads=1` | 0, 21 passed |
| `cargo clippy -p ocelli-wasm --target wasm32-unknown-unknown --no-default-features --features volume-worker --no-deps -- -D warnings` | 0 |
| host `cargo clippy ... --features volume-worker --all-targets -- -D warnings` | 0 |
| `bin/ocelli.sh fmt` | 0 |
| `bin/ocelli.sh wasm`, `wasm-decode`, `wasm-video`, `wasm-mpeg2`, `wasm-volume` | 0 each |
| `python3 scripts/pin_and_size_check.py --with-size` | 0, volume 4,407,790 bytes against ceiling 4,583,005 |
| `npm run test` | 0, 86 files, 2045 tests |
| `npx tsc --build --force` | 0 |
| `npm run lint` | 0 |
| `bin/ocelli.sh gate errors` | 0 |
| `npm run build --workspace @ocelli/core` | 0 |
| `cursor.mjs`, `mpr.mjs`, `link.mjs`, `view-tools.mjs` (with-timeout 1200) | 0 each |
| `python3 scripts/prose_check.py` | 0 |

No `target/` at the worktree root and no viewer process left running.
