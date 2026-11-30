F-253 slice 3a pass 3: 0 defects, 1 smell, 0 nitpicks.

I reviewed `git diff HEAD^ HEAD` (93023c19) against pass 2 and "Lead rulings after slice 3a review pass 2, 2026-11-30" in .claude/plans/F-253-design.md. Slice 4's S1 amendment was left to slice 4.

## What was run

- `cargo test -p ocelli-wasm --no-default-features --features volume-worker`: green. The lib suite has 173 passed and 8 ignored.
- `bin/ocelli.sh test ocelli-render`: green.
- `cargo clippy -p ocelli-wasm --target wasm32-unknown-unknown --no-default-features --features volume-worker -- -D warnings`: clean.
- `bin/ocelli.sh fmt`: clean, exit 0.
- `npx vitest run examples/folder-viewer`: 11 files, 660 passed.
- `python3 scripts/prose_check.py`: clean.
- No `target/` was left at the worktree root. The tree is clean apart from this file.

## Rulings, each re-mutated and restored with git checkout of that file

| Item | Mutation | Result |
|---|---|---|
| S2 clone | the `cell.slab.is_some()` arm charges `slab_stamp_bytes` only | red, `the_clone_term_charges_the_retained_image` |
| S2 clone | `is_some()` inverted to `is_none()` | red, the same row |
| S2 held | `slab_held_cell_bytes` returns the stamp alone | red, the clone row and `the_held_term_charges_the_retained_image` |
| S2 pin | `SLAB_IMAGE_SAMPLE_BYTES` set to 16 | red, `the_slab_byte_constants_are_pinned` and the held row |
| S2 pin | `SLAB_IMAGE_SAMPLE_BYTES` set to 4 | red, the pin, the held row and the clone row |
| N1 | graph.rs `SLAB_STAMP_SAMPLE_BYTES` set to 16, then to 4 | compile error E0080 at the assert, which names the constant |
| N1 | volume.rs's local `SLAB_STAMP_SAMPLE_BYTES` set to 16, then to 4 | red, the pin, the ceiling rows and the S2 rows |
| N2 | `runSlab` answers a -0 thickness with 0 and never calls `volume_slab` | red, "refuses a thickness-0 slab message by name", expected 1 to be 2 |

N1 is closed. graph.rs's const assert compares `size_of::<SlabSampleStamp>() as u64` with the constant, and the cast is a lossless widening. The volume.rs self-comparison is gone. The per-sample host term pin now holds Bs, because `3 * Bs == 2 * size_of::<PlaneSample>() + Bs` fails at any Bs other than 8. N2 is closed.

## Hand values, recomputed

- Samples: 340 * 340 = 115,600, and * 27 = 3,121,200.
- Request: the host runs are 3,121,200 * 24 = 74,908,800. A 340-texel `Rgba32Float` row is 5,440 bytes, which is 21.25 units of 256, so it pads to 22 * 256 = 5,632. One row set is 5,632 * 340 = 1,914,880. The value rows are 27 * 1,914,880 = 51,701,760 and the mask adds 1,914,880. The request is 74,908,800 + 51,701,760 + 1,914,880 = 128,525,440.
- Held cell: the stamp is 3,121,200 * 8 = 24,969,600, the image is the same, so one held slab costs 49,939,200.
- Boundary: 2 * 49,939,200 + 128,525,440 = 228,403,840, which is at most 268,435,456. 3 * 49,939,200 + 128,525,440 = 278,343,040, which is above it. So the budget holds three full slabs, and the comment and the pin both say three.
- Clone row: count 5 is S = 2 at step 1.0 and count 7 is S = 3, so thickness 4.0 and 6.0. One count is 12 * 24 + 768 = 1,056. The count-5 clone at the real cost is 480 + 480 = 960. The budget is 9,119. The first slab has no clone, so the room is 9,119 and (9,119 - 768) / 1,056 = 7 counts, and it admits. The re-request has a room of 8,159, which buys (8,159 - 768) / 1,056 = 6 counts, so it refuses 62. Under the stamp-only clone the room is 8,639, which buys 7 counts, so it would admit.
- Held row: the budget is 10,079. Each of cells 0 and 1 is a fresh cell, so each has a room of 10,079, buys 9 counts and admits count 5. The held sum is 2 * 960 = 1,920. Cell 2 has a room of 8,159, which buys 6 counts, so it refuses 62. Under the stamp-only held sum of 960, the room is 9,119, which buys 7 counts, so it would admit.

All of these match the tests.

## Smell

### S1. Under the documented `held` wiring, a re-request charges the requesting cell's old image twice

crates/ocelli-wasm/src/volume.rs, the clone match in `slab_draw` (the `cell.slab.is_some()` arm, near :2845) and the `slab_held_bytes` doc (near :1153).

The `slab_held_bytes` doc says it is every held cell's `slab_held_cell_bytes`, and the plan's `held` is "every cell's". That includes the requesting cell. So for a cell that holds a slab, `held` already counts its graph stamp and its retained `CellSlab.image`. The clone term now adds that cell's stamp and image again.

Here is what is actually alive while a re-request runs:
- The old graph stamp, which `held` counts.
- The old `CellSlab.image`, which `held` counts. It is replaced only after `slab_samples` returns.
- `commit_slab`'s clone of the old stamp, at graph.rs:4719. Only this is the clone term.
- The new image, `pre_apply_slab`'s clone and the incoming stamp, which are `Br` in the request.

The clone should therefore be the stamp alone. That is what it was before this round, and it was correct then, because `held` had no image term. Pass 2's sentence that the old image "is also alive ... and the clone term counts only the graph stamp" was written when nothing counted that image. Once `held` charges it, adding it to the clone counts it twice. The ruling's text, "held and the clone term both charge the retained image", carries the same double count. The implementer followed that text.

The value is wrong and errs safe. A re-request is over-charged by W * H * count * 8 bytes, so it refuses requests that fit and reports a smaller maximum than the budget allows. On the largest series that is 24,969,600 bytes, about 9 percent of the budget.

The clone row passes only because it leaves `held` at 0 while the requesting cell holds a slab, and that state is inconsistent with the documented wiring. With the wiring's `held` of 960, the correct stamp-only clone of 480 leaves 7,679 bytes of room. That buys 6 counts and still refuses. So the row's budget would need re-deriving to separate the two models.

Fix, after a lead ruling: choose one of these.
- (a) Keep the clone term at the stamp alone and leave the image to `held`. Re-derive the clone row with `held` set to the requesting cell's own 960, so that it goes red when the image is dropped from `held` but not from the clone.
- (b) Define `held` to exclude the requesting cell, and keep the clone at stamp plus image.

Either choice states in the `slab_held_bytes` doc which cells `held` covers, so slice 4's glue sums the same set.
