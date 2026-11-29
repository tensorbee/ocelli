F-253 slice 2a pass 2: 0 defects, 0 smells, 1 nitpick.

Reviewed `git diff HEAD^ HEAD` (a8580f3a) against pass 1 and "Lead rulings after slice 2a review pass 1, 2026-11-29" in `.claude/plans/F-253-design.md`.

## What was verified

- **S1, the load op.** `frame_load_op` (crates/ocelli-render/src/graph.rs:5478-5490) now reads bound, then `stale_target && !first_into_target` loads, else clears. Against the old table: the bound branch is unchanged and still `Clear(BLACK)` whatever the other answers, and the encode site still passes `(true, false, false)` for a bound viewport (graph.rs:5157-5158), so no bound-surface path moved. For every non-slab unbound pass the old and new tables agree on all four combinations of the two answers. The single changed cell is an unbound slab on an unstale, ungrouped target, which went from Load to Clear. A slab over a stack on one texture is grouped (graph.rs:5162, `slots_on_texture(...).count() > 1`), so it still clears first and loads later, and the shared-target rows confirm it. The in-crate unit row covers all six live combinations.
- **The clear colour.** Every clear in graph.rs is `wgpu::Color::BLACK`, the only `LoadOp::Clear` sites being graph.rs:5484 and 5488. wgpu is pinned `=30.0.1` (Cargo.toml:97, Cargo.lock wgpu-types 30.0.1), and wgpu-types-30.0.1 src/lib.rs:354-359 defines `BLACK` as r 0, g 0, b 0, a 1. So alpha 1.0 on the uncovered pixel is the specified clear colour, not a fit to the readback. A stale pixel would also read alpha 1.0, so red is the column that tells the two apart, and the row asserts red bit-equal to 0.
- **The pan row's geometry.** `panned_camera` sets x translation -2. With translate (3.0, 0.5), scale 1 and image centre 1.0, canvas = 3 + (image - 1) inverts to image = canvas - 2, so device centres 0.5 to 3.5 map to -1.5, -0.5, 0.5, 1.5: pixels 0 and 1 discard, 2 and 3 select texels 0 and 1. Pixel 1 is drawn in frame 1 and uncovered in frame 2, as the doc says.
- **S2, the hand values.** PS3.3 C.11.2.1.2.1 with c' = c - 0.5 and w' = w - 1, recomputed in f64. AC3 texel 1 (30, 30, 30), c' 149.5, w' 399: ((30 - 149.5) / 399 + 0.5) * 255 = 51.1278195, over 255 0.2005012531, f32 0.20050125. AC4 texel 1 raw 30 staged by C.11.1 as -1 * 30 + 1000 = 970, c' 859.5: ((970 - 859.5) / 399 + 0.5) * 255 = 198.1203008, over 255 0.7769423559, f32 0.7769424. Both inside the linear segment, no clamp. Both literals match. The texel 0 AC values are unchanged from pass 1, which already verified them.
- **N1 to N4.** The CAMERA_WGSL doc names `tier_b_fragment_module()` and `slab_module()`, and the GRAPH_WGSL doc says binding 4 comes from the snippet concatenated ahead of it. The slab Nearest override is gone. A slab's `interpolation` starts `Nearest` at registration (graph.rs:1476), the only write is in `set_stack_interpolation` (graph.rs:3129) behind a `Pass::Stack` guard, and no path reassigns a viewport's pass kind, so the removal cannot change an upload. AC3's doc names `slab_blend_readback_follows_one_voi_after_the_stored_reduction` and AC10. CAMERA_WGSL is `pub(crate)` and gone from the lib.rs re-export.
- **Existing rows unchanged.** The diff edits AC3 and AC4 and adds the pan row. No other test's expected value moved.

## Runs

All with `CARGO_TARGET_DIR=/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/target-f253`. `bin/ocelli.sh test ocelli-render` green. `bin/ocelli.sh gate gpu` ALL GREEN. The pan row, both fitted camera rows and every stack, ortho and slab row ran and passed on a real adapter. `bin/ocelli.sh clippy ocelli-render`, `bin/ocelli.sh fmt` and `python3 scripts/prose_check.py` green. No `target/` at the worktree root.

Mutations, each restored with `git checkout` of that file only, run with `cargo test -p ocelli-render --test slab -- --ignored`:

| Mutation | Result |
|----------|--------|
| graph.rs `frame_load_op`: an unstale unbound target loads (`else if !stale_target { Load }`), the slab load restored and widened | red, `a_panned_slab_on_an_unbound_target_reads_the_clear_colour` only, at tests/slab.rs:1119 "the uncovered pixel kept a stale draw", red 1045254196 (0.20050126) against 0. The other 12 slab rows stay green |
| slab.wgsl:64 `let x = 1 - i32(mapped.x);`, texel columns mirrored | red, both fitted camera rows at the MIP blend (AC3 0.20050126 against 0.877193, AC4 0.7769424 against 0.85213035), plus seven older slab rows |

## Nitpicks

**N1. crates/ocelli-render/tests/slab.rs:809-815 and 933-939.** The constant column 30, 30, 30 reduces to the same value as texel 0's composite, which is also its centre sample 30 (AC4 staged 970 for both). So the Composite iteration of each loop reads identical pixels 1 and 2 and cannot see a mirrored index. The rows still go red on a mirror through MIP, MinIP and Average, as the mutation shows, so this is not a test that cannot fail. It only matters for a blend-specific index defect in the composite branch, which the shared index at slab.wgsl:64 does not allow today. Fix, if wanted: pick a constant that no blend of texel 0 produces, for example 100, 100, 100 in AC3, which draws ((100 - 149.5) / 399 + 0.5) * 255 = 95.8647 under every blend, and the raw constant that stages to a similarly distinct value in AC4.
