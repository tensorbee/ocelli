F-252 slice D pass 2: 0 defects, 0 smells, 0 nitpicks.

Reviewed `git diff HEAD^ HEAD` at 93aac861 in the f252d worktree. I checked it
against pass 1 (`.claude/reviews/F-252-sliceD-pass-1.md`) and the "Lead rulings
after slice D review pass 1, 2026-11-30" in `.claude/plans/F-252-design.md`.
Every ruling item is closed. Each new row goes red under the mutation it names.

## What was run, all green on the unmutated tree

- `cargo test -p ocelli-wasm --no-default-features --features volume-worker`:
  168 passed, 8 ignored. That is pass 1's 165 plus the three new rows.
- `bin/ocelli.sh test ocelli-volume`: 165 passed. `bin/ocelli.sh test
  ocelli-viewport`: 111 passed.
- The wasm32 volume clippy line with `-D warnings`: clean. `cargo fmt --check`
  over the three touched crates: clean.
- `bin/ocelli.sh wasm-volume`: built from the clean tree.
  `python3 scripts/pin_and_size_check.py --with-size`: OK. The volume module is
  4,373,136 bytes against a 4,364,767 baseline and a 4,583,005 ceiling, 56
  bytes under pass 1's build.
- `npx vitest run examples/folder-viewer`: 681 passed, pass 1's 679 plus the
  S3 and N2 rows. `npm run lint`: clean. `python3 scripts/prose_check.py`:
  clean.

## Ruling items

- **D1, closed.** `HeldPlane::offset_from_plane` is now `pub` in
  `crates/ocelli-volume/src/sync.rs:172`. `HeldPlane` is re-exported from
  `crates/ocelli-viewport/src/link.rs:29`. `cursor_distance`
  (`crates/ocelli-wasm/src/volume.rs:3680`) now just calls
  `offset_from_plane` on the hold moved to `index`, with no product rebuilt
  from the index. I recomputed the row by hand from PS3.3 C.7.6.2.1.1. The
  hold at k 7 sits at z = 0 + 7 x 3 = 21, so the point at z 26 has an offset
  of exactly 5.0. The fractional index is 7 + 5/3 = 8.667, past the 7.5 face
  of an 8-slice extent, so the answer is Edge. With `5.0 < 5` false the
  answer is threshold. That matches cornerstone3D 5.8.2's `distance <
  this.configuration.displayThreshold` at
  `@cornerstonejs/tools/dist/esm/tools/ReferenceCursors.js:275` (package
  version 5.8.2). The old recomputation gives `(8.666666666666666 - 7) * 3 =
  4.999999999999998`, which would draw. I restored the recomputation and
  `the_cursor_threshold_reads_the_holds_own_offset` went red.
- **D2, closed.** `the_cursor_holds_an_acquired_target_at_its_own_spatial_slice`
  holds stack position 1, which is spatial slice 3 under the reverse staging.
  I changed `cursor_held_index`'s acquired arm to `Some(index)` and that row
  went red.
- **D3, closed.** The second fixture is `cursorRecord(2).slice(0, 157)`. Its
  header and first target are valid, its echo is `RESIDENCY`, and it is one
  byte over 156. So once the S3 echo check passes, only the length rule can
  refuse it. I changed `volume-worker.js:723` from `!==` to `<` and
  `parses the cursor record by exact length` went red.
- **S1, closed.** `cursor_whole_index` is deleted. The stamp now goes through
  `parse_request`. The bare `mode() == 4` is gone, and so is the copied
  mode-to-name table. The page-index match now reads `PlaneName::Acquired`.
  `staged_slice` is the one `stack_slice` lookup that `plane_draw` and the
  cursor share. The diff adds no `as` cast.
- **S2, closed.** The frame-of-reference row now asserts the residency, mode
  and index echo, both for the cell source and for each missing-UID
  spelling. I swapped `cell.residency, stamp` for `0, None` in that refusal
  and the row went red.
- **S3, closed.** `runCursor` checks each parsed target's `residencyId`
  against the residency it resolved, and refuses a mismatch. Both values are
  JS numbers, the record's through `Number(getBigUint64)` at
  `volume-worker.js:701`, so the strict `!==` is sound. I replaced the
  condition with `false` and the new row went red.
- **S4, closed.** The sagittal x 0.25 row is there. It has offset -0.75 and
  f = 0.5, so the answer is `Moved(1)` with distance 0.25 - 0.5 = -0.25 and
  page (4.0, 2.5). That matches my recomputation. The z 9 row now asserts page
  (1.5, 3.5) and not outside. I changed the distance to its absolute value
  and both the sagittal row and the threshold row went red.
- **N1, closed.** The doc on `distance_mm` now says 0.0 for a
  frame-of-reference or degenerate answer. It also says that threshold, edge
  and outside answers carry the distance.
- **N2, closed.** In Rust, `volume_cursor_point` refuses a frame text over
  `CURSOR_FRAME_BYTES` as `cursor-uid-too-long`, code 59. The row checks
  both sides of the boundary: a 64-byte UID links and comes back whole in the
  header, and 65 bytes refuses. Raising the bound to 65 turned that row red.
  On the JS side, `validateCursorSource` refuses a frame over 64 characters.
  The `REFUSAL_NAMES` pin includes 59. Raising the JS bound to 65 turned that
  row red.

## The two judgement calls

- **Deleting `cursor_whole_index` is sound.** `parse_request`'s `named`
  closure calls `plane_index` for modes 0 to 3. That is the same finite,
  non-negative, integral, in-range domain the deleted copy checked, so
  nothing reaches `named_hold` that the old path refused. Mode 4 never
  checked its index before or after the change. `parse_request` puts no
  bound on the oblique angles, so the f32 round trip of the stamp's
  `horizontal()` and `vertical()` cannot turn an oblique cursor into
  `Degenerate`. A mode outside 0 to 4 now answers `Degenerate` through
  `Err(PlaneMode)`, where it used to take the coronal fallthrough. That is
  stricter and correct.
- **Refusing a residency mismatch by name, instead of dropping the
  resolution, is sound and is the stronger of the two options the ruling
  allowed.** `volume_cursor_cell` and `volume_cursor_point` take only target
  viewports, so the check is the only place the series the message named is
  compared with what the cell holds. Every target record, the refusals
  included, echoes `cell.residency`. So a target that refuses legitimately,
  for example on the frame of reference, still matches and does not trip the
  check. No page consumer of the `cursor` reply exists on this branch yet, so
  the code `ExportUnavailable` cannot yet be read as poisoning anything.

## Merge with sprint/s49

`git merge-tree --write-tree HEAD sprint/s49` merges
`crates/ocelli-viewport/src/link.rs` cleanly. Slice D adds
`pub use ocelli_volume::HeldPlane;` right after the `FrameOfReferenceUid`
re-export. Slice B adds its grouped `pub use ocelli_volume::{DEAD_ZONE_MM, ...,
within_display_threshold}` after a blank line at the same point. The merged
file keeps both, `HeldPlane` first, with no duplicate name. `ocelli-volume`'s
`lib.rs` already exports `HeldPlane` and every name in slice B's list.
`sync.rs` merges cleanly as well. The one conflict is in
`.claude/plans/F-252-design.md`, where both branches appended lead rulings.
That is prose, it is resolved by keeping both sections, and it does not break
the build.

## Housekeeping

After each mutation I restored the file with `git checkout` of that file
only. `git status` shows only the existing untracked `.venv`, `node_modules`
and `tools/bench/node_modules`. Every Rust mutation ran under host
`cargo test` only. `pkg-volume` was built once from the clean tree before the
mutations and was never built from a mutated tree. There is no `target/` at
the worktree root.
