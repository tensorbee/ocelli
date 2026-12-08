# F-296 review, pass 3

**Reviewed**: staged tree `53b85e308a9ee97e9f4b82ca1dd64ce5a78d41d9` (confirmed with `git write-tree` before and after the pass) against HEAD `ee974a20` (F-120). Remediation range `git diff 8da5b1d057e661cc2f9a017998de1e006a694718 53b85e308a9ee97e9f4b82ca1dd64ce5a78d41d9`, the repair of pass 2 D1. During the pass the author session made unstaged edits to `docs/sprints/BACKLOG.md`, `CURRENT_SPRINT.md`, `SPRINT_PLAN.md`, `allocation.json` and an untracked `.claude/plans/F-297-design.md`. They are outside the reviewed tree and were not read as evidence or touched.
**Author / reviewer**: author is the implementing agent of F-296. Reviewer is an independent subagent that wrote none of the change, its design, its remediations or the earlier reviews. It read the approved plan and both earlier reviews, all authored by others.
**Result**: 3 defects, 1 smell, 4 nitpicks

## Acceptance challenged

- **Pass 2 D1, unlit capacity.** Independently derived on the real adapter (46 slots, tier A): a one-row source 47 bricks wide, zoom chosen so the unlit hull runs from index 32 to 2943, which is one voxel short of brick 46's face. The unlit view drew with exactly 46 bricks. At HEAD's unconditional margin it would need 47 and be refused, so the reported repair holds. Turning diffuse on for that held view refused `ray-capacity`, the canvas hash was unchanged, the page kept the default controls, and a following ambient change and a pan away and back both applied, the pan drawing 46 bricks again. The capacity refusal therefore changes no hidden state.
- **AC3 native row.** `an_unlit_footprint_spends_no_slot_on_the_margin` re-derived by hand: box x in `[127.75, 150]`. Brick 1's cells end at `127.5 + 1/16 = 127.5625`, a gap of 0.1875, so `Cells` culls it. With the margin it ends at `128.5625` and is kept. Brick 2 starts at `127.4375` (or `126.4375`) and is kept. y `[10, 20]` and z one brick deep. Expected `[2,0,0]` and `[1,0,0],[2,0,0]`, as asserted.
- **AC7, held view rebind.** Mutation `rebind` forced false turns the tracked `raySeams` red with the edge column at 65 against the fresh draw's 38, so the author's claim is confirmed.
- **rayCulling's new assertion.** Mutation forcing `Footprint::Cells` on the camera path (`stage_prepared_ray`) turns it red, "the gradient margin binds brick column 25 [36,36], 36 !== 38", and `raySeams` red too.
- **Footprint state agreement.** Every writer of `cell.ray_appearance` was traced. The two resets at `volume.rs:2706` and `:3398` clear `cell.ray` in the same step. `change_ray_appearance` requires a held ray and commits the appearance only after the rebind presents. Device-loss reshow takes `cell.ray` and rebinds from scratch with the cell's current footprint. So the held binding is always computed with the cell's current footprint, and `stage_ray` recomputing the held prefix with the current footprint compares like with like. Two cells sharing a residency carry independent footprints, and the frame settle takes the union of their bindings.
- **Presentation refusal after a rebind, both directions.** Probe through the page with the existing `refuse resize` injection on the AC7 view: Cells to Gradient refused `ray-not-presented` and kept the unlit row, the retry applied and matched a fresh lit draw, Gradient to Cells refused and kept the lit row, and a later window change redrew a row equal to a fresh draw at that window. All four comparisons equal. See S1 for the same probe without the restore.
- **`plan_binding` with `advance` false.** A complete held binding stays complete with the new visible count. An incomplete one keeps its prefix count clamped to the new total, so an appearance change never advances the progressive reveal and never turns a complete binding incomplete. The page's capture gate, which reads resident against total, therefore cannot be opened by a stale count. The new prefix of an incomplete binding can contain margin bricks in index order, which is the F-120 progressive rule, not a new hazard.
- **Readout after a rebind.** See D1.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `bin/ocelli.sh test ocelli-volume` | tree 53b85e30 | now | 0, `select` 15 passed |
| `bin/ocelli.sh cargo test -p ocelli-wasm --features volume-worker --lib` | tree 53b85e30 | now | 0, 280 passed, 21 ignored |
| `bin/ocelli.sh test ocelli-render --test ray_gradient`, `ray_selection`, `raycast`, each `-- --include-ignored --test-threads=1` | tree 53b85e30, real adapter | now | 0 each, 2, 2 and 42 passed |
| `bin/ocelli.sh gate gpu` | tree 53b85e30 | now | 0, ALL GREEN |
| `bin/ocelli.sh clippy` for ocelli-volume, ocelli-render, ocelli-wasm, and the wasm32 `volume-worker` clippy with `-D warnings` | tree 53b85e30 | now | 0 each |
| `bin/ocelli.sh viewer-browser-prepare` then `OCELLI_F255_TIER=A node examples/folder-viewer/tests/browser/volume-ray.mjs` | tree 53b85e30, equipped Mac, 46 slots | now | 0, "Turning diffuse on rebound 1 to 2 bricks and matched a fresh draw" |
| Probe 1, scratch copy of the staged test, capacity and chip | tree 53b85e30 build | now | unlit 46 bricks, diffuse refused `ray-capacity`, canvas hash unchanged, retry and pan valid, chip stale (D1) |
| Probe 2, refusal injection on the AC7 view | tree 53b85e30 build | now | four comparisons equal |
| Probe 2 with the post-rebind `restore_binding` block removed from `ray.rs` | mutated build | now | refused diffuse-off changed the lit edge columns 481 to 486 from 38 to 65, and a window redraw kept them wrong, 37 against 63 (S1) |
| Probe 3, the tracked `rayCulling` and `raySeams` functions | clean build | now | both pass |
| Probe 3 with `rebind` forced false | mutated build | now | `rayCulling` pass, `raySeams` red at the centre row |
| Probe 3 with the camera path forced to `Footprint::Cells` | mutated build | now | both red |
| `Footprint::Cells => NEIGHBOUR_CELLS` in `select.rs` | mutated | now | red at `tests/select.rs:620` |
| `diffuse() >= 0.0` in `RayAppearance::footprint` | mutated | now | `diffuse_above_zero_reads_the_gradient` red |
| Tier B browser, latency | not run | prior receipts only | see Limitations |

Every mutated tracked file had an empty `git diff` before mutation and after `git checkout --`. The wasm artefacts were rebuilt clean after the last mutation (prepare exit 0). Probe scripts and logs are in `scratchpad/review-f296-p3/`.

## Defects

### D1, the page's brick readout is stale after an appearance change rebinds

**Where**: `crates/ocelli-wasm/src/volume/ray.rs:189-230` (`AppearanceFacts` carries no brick counts and no level readout), consumed by `examples/folder-viewer/src/page.html:22491` and `:23368-23382`.
**What**: turning diffuse on or off now changes the bound set, but the appearance reply reports neither resident nor total nor the readout, and the page sends no draw after it. The chip and its title keep the counts of the last camera draw. Reproduced: an unlit view drawing 45 bricks, diffuse set to 0.5, the title still reads "Drawing level 0, 45 of 45 bricks bound." with no ray reply after the change, while a draw at the same camera reports 46 of 46. The readout's `visibleBricks` also now depends on the footprint, so it can go stale the same way.
**Why it is wrong**: a visible statement of fact on the page is false (microscope section 3, and the "inspect the sink" rule). Before the remediation an appearance change never changed the binding, so the chip was true. F-120 decision 15 makes the title the full sentence of the binding state.
**Evidence**: probe 1, fields `smallUnlit`, `lit`, `drawsAfterAppearance: 0` and `freshLit` in `scratchpad/review-f296-p3/probe.log`.
**Scope and regression**: introduced by the pass 2 remediation. Affects the chip, its title and aria-label, and any consumer of `mprRayFacts` counts after a diffuse change. The capture gate is not affected, see Acceptance. Smallest repair: carry resident, total and the readout in the appearance reply when the footprint changed, or have the page invalidate the chip or request a draw. Regression: a browser assertion that the title after a diffuse rebind names the fresh draw's count.

### D2, the plan's scope, state, ownership and boundary sections are false after the remediation

**Where**: `.claude/plans/F-296-design.md:50`, `:63`, `:67`, `:97`.
**What**: ":50 No Rust API changes", but `ocelli_volume::Footprint` is new public API and `Volume::select_bricks` gained a parameter. The same line scopes the change to the shader, the selector and docs, leaving out `ocelli-wasm`. ":63 Not applicable ... the worker's binding states are F-120's", but an appearance change is now a binding transition with an invariant the code depends on, that the held binding was computed with the cell's current footprint. ":67 Not applicable. No resource is created or released", but the appearance path now uploads brick textures and settles them. ":97 Render-loop allocation: none, shader only", but the worker path changed.
**Why it is wrong**: false claims in prose block (microscope severity table). The invariant at :63 is the one this pass had to reconstruct from every writer of `ray_appearance`.
**Evidence**: `git diff ee974a20 --cached -- crates/ocelli-volume/src/lib.rs crates/ocelli-wasm`. `stage_ready_bricks` is called from `change_ray_appearance` at `ray.rs:315`.
**Scope and regression**: plan prose only. Rewrite the four lines, stating the footprint invariant and the upload and settle on a rebind.

### D3, "an unlit ray reads no neighbour" is false

**Where**: `crates/ocelli-volume/src/select.rs:13` and `:48`, `crates/ocelli-wasm/src/volume/ray_appearance.rs:38-39`, `.claude/plans/F-296-design.md:41`.
**What**: `raycast.wgsl:278-280` computes all three central differences for every sample, loading six neighbours, whatever the weights. With diffuse 0 the pixel does not depend on them only because `shade_of` multiplies the facing term by 0, and returns the same `ambient` when the gradient length is 0. The `Cells` footprint is sound for that reason, not because the reads do not happen.
**Why it is wrong**: a false claim in a doc comment and in the plan (microscope section 3). It also hides the coupling the footprint depends on. `NEIGHBOUR_CELLS`'s doc names its coupling to the shader, and this one is named wrongly, so a later term that makes an unlit pixel depend on the gradient, such as the gradient-magnitude opacity this plan lists as a non-goal, would leave `Cells` culling neighbours an unlit ray needs, with no comment pointing at it.
**Evidence**: `raycast.wgsl:263-288` read. No shader branch tests `shade.diffuse` before the gradient.
**Scope and regression**: prose only. Say that an unlit pixel does not depend on any neighbour because `shade_of` multiplies the facing term by diffuse 0, and name that coupling at `Footprint::Cells` and in `RayAppearance::footprint`.

## Smells

### S1, the post-rebind restore on a presentation refusal is load-bearing and nothing tracked executes it

**Where**: `crates/ocelli-wasm/src/volume/ray.rs:351-360`.
**What**: when a footprint change rebinds and the presentation then refuses, `restore_binding` with the previous footprint puts the held binding back. Removing it leaves no tracked test red, because no tracked case refuses an appearance change that crosses diffuse 0 (the injected refusals change opacity, `volume-ray.mjs:855-856`, and the tier B peer rollback edits opacity). Without it, a refused diffuse-off change leaves the Cells binding under the restored lit appearance. The next same-camera draw does not rebind either, because `stage_ray` recomputes the held keys with the cell's Gradient footprint and finds them equal to the candidate. The edge column stays wrong until the camera changes.
**Evidence**: probe 2 with the block removed. The lit row's edge columns 481 to 486 read 65 against 38 after the refused change, and 63 against 37 after a later window redraw. With the block in place all four comparisons are equal. Restored and rebuilt.
**Scope and regression**: correct today, so a smell, but it is the quietly wrong pixel this story exists to remove, guarded only by reading. Smallest regression: in `raySeams` or `appearanceLifecycle`, arm `refuse resize`, refuse a diffuse 1 to 0 change on the AC7 view, then require the row after a window change to equal a fresh draw, as probe 2 does.

## Nitpicks

- **N1** (carried from pass 1, not remediated) `examples/folder-viewer/tests/browser/volume-ray.mjs:1174-1181`. The comment still says both seams stay visible although about half the columns are on screen, and line 1178 runs past the file's width.
- **N5** `.claude/plans/F-296-design.md:78`. AC7 sits between AC5 and AC6 in the inventory.
- **N6** `crates/ocelli-volume/src/select.rs:13`, a 107-column doc line among wrapped ones.
- **N7** `crates/ocelli-wasm/src/volume/ray.rs:303-325`. The rebind stages and can upload bricks before the surface and held-camera checks at `:330-335`, so a change that will refuse `ray-not-presented` uploads first and relies on the settle to release. Checking first would avoid the work. Also, `rayCulling`'s new `shade(0.5, 0.5)` waits on the applied diffuse and would time out without a clear message if an adapter refused the lit rebind for capacity. On this adapter it binds 38 of 46.

## Closure of pass 2

| Pass 2 finding | Status | Evidence |
|----------------|--------|----------|
| D1 unconditional margin cost unlit views capacity | Closed, with new findings D1 to D3 and S1 on the repair | unlit 46 bricks drawn at 46 slots where the margin needs 47, native unlit row red under mutation |
| N1 browser seam comment and slicing | Open, nitpick | unchanged |
| N3 `>` against `>=` undistinguished | Open, pre-existing F-120, out of scope | not in the remediation |
| N4 clip-face divergence has no artefact | Open in the reviewed tree | plan:30 still says "raised to the operator". An untracked `F-297-design.md` titled "Clip-face shading gradient parity with the reference" appeared during the pass, unstaged, so it is not part of this tree |

## Verified clean

- Every writer of `cell.ray_appearance` (`volume.rs:2706`, `:3398`, `ray.rs:377`) and every reader of the footprint (`prepare_ray`, `stage_prepared_ray`, `finish_ray` through `RayCandidate.footprint`, `change_ray_appearance`). The held binding's footprint equals the cell's in every order checked: appearance then camera, camera then appearance, capacity refusal, presentation refusal, device-loss reshow and two cells on one residency.
- `change_ray_appearance` refusal paths. A capacity refusal is raised by `plan_binding` before any upload or bind and changes nothing. A staging failure returns before the binding changes and settles. A presentation refusal restores the binding, then the uniforms and a present, then settles. `held.resident` and `held.total` are written only on success. Every settle is outside a ray frame, which F-120 decision 11 allows.
- The selector change: `margin` is 0 or one cell, added before `level_centre` as before. Guard band unchanged. `ray_gradient.rs` and `ray_selection.rs` pass `Gradient`, matching their diffuse-on fixtures.
- The LLD `volumes.md` paragraph matches the code. `render-graph.md`'s "`set_shade` ... does not upload a brick" is about the graph method and stays true. README, `use.html` and `more.html` state no neighbour or footprint rule, and `more.html:1398` "A refused edit keeps the last applied controls and picture" held for the capacity refusal in probe 1.
- Boundary and tier: no wasm-bindgen outside `ocelli-wasm`, no pixels across the boundary, no `unsafe`, no new allocation in the frame path. Tier C still has no volume ray.

## Limitations and handoff

- Tier B was not run. The probes ran on tier A only, on one adapter with 46 slots.
- Probes are scratch copies of the staged test file with absolute imports. They are evidence for this pass, not tracked tests.
- The full tracked suite was not re-run under the S1 mutation. "No tracked test goes red" is derived from the list of refused appearance changes in the tracked browser files, every one of which leaves diffuse unchanged.
- Latency was not re-measured. The plan's 0.80 ms stands as a prior receipt against an earlier tree, and the appearance path now does selection work on a diffuse change, which that figure does not cover.
- Next owner: implementation remediates D1 to D3 and S1. A fresh independent pass then reviews the changed material.
