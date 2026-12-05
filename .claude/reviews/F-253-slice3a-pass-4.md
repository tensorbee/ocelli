F-253 slice 3a pass 4: 0 defects, 0 smells, 0 nitpicks.

I reviewed `git diff HEAD^ HEAD` (bfc87c36) against pass 3 and "Lead rulings after slice 3a review pass 3, 2026-11-30" in .claude/plans/F-253-design.md.

## What was run

- `cargo test -p ocelli-wasm --no-default-features --features volume-worker`: green. The lib suite has 173 passed and 8 ignored.
- `cargo clippy -p ocelli-wasm --target wasm32-unknown-unknown --no-default-features --features volume-worker -- -D warnings`: clean.
- `bin/ocelli.sh fmt`: exit 0.
- `python3 scripts/prose_check.py`: exit 0.
- No `target/` was left at the worktree root. The tree is clean apart from this file and the untracked worktree links.

## The ruling, item by item

- The clone term in `slab_draw` is now `slab_stamp_bytes` of the cell's `slab_stamp`, whether or not the cell still holds `cell.slab`. That is the stamp `commit_slab` clones and nothing more. The plane draw's term was already the stamp alone and is unchanged apart from its comment.
- The `slab_held_bytes` doc says `held` is every held cell's `slab_held_cell_bytes`, the requesting cell included, each the stamp plus the retained `SlabImage`. The `slab_held_cell_bytes`, `slab_ceiling` and `slab_max_for_plane` docs say the same and no longer charge the image in the clone. No comment in volume.rs still describes the withdrawn double count.
- The three `allow(dead_code)` attributes give a reason. `slab_held_cell_bytes` has no non-test caller now that the clone stopped using it, so the attribute is needed until slice 4's glue sums it.
- The clone row, renamed `the_clone_term_leaves_the_retained_image_to_held`, computes `held` from the cells' real stamps through `slab_held_cell_bytes`, asserts 960 and sets it, so `held` is at the requesting cell's own real held cost.
- The `SLAB_HOST_BYTES` comment and its pin are unchanged, and both still say three. That derivation is for a fresh cell's request beside held slabs, and a fresh cell has no clone term, so the clone change does not move it.

## Hand values, recomputed

- Clone row. One count costs 12 * 24 + 768 = 1,056. Count 7 is 7 * 1,056 + 768 = 8,160. The count-5 stamp is 12 * 5 * 8 = 480 and the image is the same, so held is 960. Budget 9,647. First slab: room 9,647, (9,647 - 768) / 1,056 = 8,879 / 1,056 = 8 counts, so count 5 admits. Re-request: room 9,647 - 960 - 480 = 8,207, 7,439 / 1,056 = 7 counts, so count 7 admits at max_tex_3d 7. The withdrawn accounting gives a room of 9,647 - 960 - 960 = 7,727, and 6,959 / 1,056 = 6 counts, so it refuses. The correct model needs 9,600 and the mutation needs 10,080, so 9,647 separates them.
- Held row, unchanged. 10,079 - 1,920 = 8,159 buys 6 counts and refuses. The stamp-only 10,079 - 960 = 9,119 buys 7 and would admit.
- Budget comment. 340 * 340 * 27 = 3,121,200 samples. The stamp is 24,969,600, and stamp plus image is 49,939,200. The row is 5,440 bytes, padded to 5,632, and a row set is 1,914,880. The request is 74,908,800 + 51,701,760 + 1,914,880 = 128,525,440. Two held plus a request is 228,403,840, inside 268,435,456. Three held plus a request is 149,817,600 + 128,525,440 = 278,343,040, above it. Three.

All of these match the code and the tests.

## Mutations, each restored with git checkout of volume.rs

| Mutation | Result |
|---|---|
| `slab_draw`'s clone charges `slab_held_cell_bytes`, the image added back | red, `the_clone_term_leaves_the_retained_image_to_held` |
| `slab_held_cell_bytes` charges the stamp alone | red, the clone row and `the_held_term_charges_the_retained_image` |
| `slab_draw`'s clone set to 0 | red, `the_clone_term_survives_the_plane_request` |
| `SLAB_IMAGE_SAMPLE_BYTES` set to 16 | red, `the_slab_byte_constants_are_pinned`, the held row and the clone row |
| `plane_draw`'s clone charges `slab_held_cell_bytes` | green. This is the host-unreachable GPU arm that the pass 2 S1 amendment gives to slice 4's `gate gpu` rows, so it is not a finding here |

No regression against pass 2 or pass 3. The pass 2 N1 and N2 fixes and the S3 reach fold were not touched by this commit.

## Observation for the lead, not a finding

The "three full slabs" count holds for a first draw. Once three cells hold full slabs, a full-thickness re-request on any of them costs 149,817,600 + 24,969,600 + 128,525,440 = 303,312,640, which is above the budget. So that cell's reported maximum drops below full thickness. With two held, a re-request costs 253,373,440 and fits. That is what the ruled accounting says should happen, and the comment's arithmetic is right, so this is not a wrong value. It is noted here in case the comment should say that only two of the three can redraw at full thickness.
