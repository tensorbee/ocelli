# F-296 review, pass 4

**Reviewed**: staged tree `fd0b8459fbfae7744943a15dfc6eb05d87d2f900` (confirmed with `git write-tree` before and after the pass) against HEAD `d95f1ba0`, whose only change over `ee974a20` is the F-297 intake in `docs/sprints` and `.claude/plans/F-297-design.md`. Remediation range `git diff 53b85e308a9ee97e9f4b82ca1dd64ce5a78d41d9 fd0b8459fbfae7744943a15dfc6eb05d87d2f900 -- crates examples docs/lld .claude/plans/F-296-design.md`, seven files. No unstaged paths at the start of the pass.
**Author / reviewer**: author is the implementing agent of F-296. Reviewer is an independent subagent that wrote none of the change, its design, its remediations or the three earlier reviews.
**Result**: 2 defects, 0 smells, 4 nitpicks

## Acceptance challenged

- **Pass 3 D1, the redraw after diffuse crosses 0.** A scratch probe on a fresh ramp series, tier A, 46 slots. Unlit at the edge pan the chip read "1 of 1 bricks bound". Turning diffuse on produced a page ray reply at the same pan with 2 of 2 bound, level readout 2 of 3 in view, and the title "Drawing level 0, 2 of 2 bricks bound.", equal to a fresh lit camera at that pan (2 of 2, 2 of 3 in view). A change from 1 to 0.5 diffuse, which does not cross 0, sent no ray request. **Reset appearance** from lit, which also crosses 0 through the same reply handler, redrew to 1 of 1 and the matching title. A diffuse-off change still in flight when the cell left 3D was applied with no redraw, and the next 3D entry drew fresh facts. Every page caller of the worker's appearance change, the controls, clip edits, reset and the add-clip reset, goes through `volumeSendRayAppearance`, so no page path crosses 0 without the handler. There are no other appearance presets.
- **The worker after the redraw.** The same-camera ray following the rebind reported `brickUploads` 3 against the appearance reply's 3 and `submissions` 6 against 6. So `stage_ray` recomputed the held keys with the cell's new footprint, found them equal (`rebound` false, no upload), and `present_frame`'s repeat rule held (no submission). Resident and total in that reply equal a fresh draw's. Read from `ray.rs:849-925` and `:966-1000` and observed in the probe.
- **Pass 3 S1, the restore.** The tracked `raySeams` was run alone through a scratch copy of the staged file. With the `restore_binding` block at `ray.rs:351-360` removed and the module rebuilt, it went red at "a refused diffuse change restores the gradient binding", the edge columns 65 against 38. Restored, rebuilt, green. The author's claim holds.
- **The browser D1 wait discriminates.** With the page's `vp.mprPlaneDirty = true; volumeSchedule();` block removed and the module rebuilt, `raySeams` timed out on the `relit` wait. The vitest case goes red under the same removal ("expected +0 to be 1") and under a redraw on every lit reply instead of on a crossing ("expected 2 to be 1").
- **Composition, the cell footprint against the shader's fallback.** Independently derived from `tests/select.rs:610`: with `Cells`, the box x in `[127.75, 150]` keeps brick 2 alone, yet it reaches cell 128, whose -x neighbour 127 is in brick 1. The binding is complete and that neighbour's brick is not bound, so `neighbour_stored` returns the centre sample on a complete binding. The probe's unlit edge view, 1 of 1 bound with the hull on cell 63, is the same case on the GPU. See D1.
- **Refusal routes of the appearance rebind, against the plan's state table.** A capacity refusal is raised inside the staging closure before any bind. A staging refusal, an upload or `bind_volume_ray` failure, settles and returns at `ray.rs:320-323` with no rebind and no uniform write, because `bind_volume_ray` validates before it replaces the binding and the uniforms are written only later. A presentation refusal rebinds the previous footprint and restores the uniforms. See D2.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `bin/ocelli.sh test ocelli-volume` | tree fd0b8459 | now | 0 |
| `bin/ocelli.sh cargo test -p ocelli-wasm --features volume-worker --lib` | tree fd0b8459 | now | 0, 280 passed, 21 ignored |
| `bin/ocelli.sh test ocelli-render --test ray_gradient`, `ray_selection`, `raycast`, each `-- --include-ignored --test-threads=1` | tree fd0b8459, real adapter | now | 0 each, 2, 2 and 42 passed |
| `bin/ocelli.sh gate gpu` | tree fd0b8459 | now | 0, ALL GREEN |
| `bin/ocelli.sh clippy` for ocelli-volume, ocelli-render, ocelli-wasm, and `cargo clippy -p ocelli-wasm --target wasm32-unknown-unknown --features volume-worker --all-targets -- -D warnings` | tree fd0b8459 | now | 0 each |
| `npx vitest run examples/folder-viewer/src/page-volume.test.ts` | tree fd0b8459 | now | 0, 135 passed |
| Same vitest, redraw block's `volumeSchedule()` removed | mutated page.html | now | 1, "redraws the held camera when diffuse crosses 0" red |
| Same vitest, condition changed to any lit reply | mutated page.html | now | 1, same case red |
| `bin/ocelli.sh viewer-browser-prepare`, then `OCELLI_F255_TIER=A node examples/folder-viewer/tests/browser/volume-ray.mjs` | tree fd0b8459, equipped Mac, 46 slots | now | 0, "Turning diffuse on rebound 1 to 2 bricks and matched a fresh draw" |
| Probe 4, tracked `raySeams` plus a `crossings` case | tree fd0b8459 build | now | `raySeams` pass, `crossings` figures above |
| Probe 4 `raySeams`, page redraw removed | mutated build | now | red, `relit` wait timed out |
| Probe 4 `raySeams`, appearance `restore_binding` removed | mutated build | now | red, edge columns 65 against 38 |
| Tier B browser, latency | not run | prior receipts only | see Limitations |

Every mutated tracked file had an empty `git diff` before mutation and after `git checkout --`. The wasm and viewer were rebuilt clean after the last mutation, prepare exit 0, and the full browser run above used that build. Logs and the probe are in `scratchpad/review-f296-p4/`.

## Defects

### D1, "an unbound neighbour brick only happens while the prefix is incomplete" is false under the cell footprint

**Where**: `crates/ocelli-render/shaders/raycast.wgsl:185-187`, `docs/lld/render-graph.md:346-348`, `.claude/plans/F-296-design.md:40`.
**What**: all three say a neighbour whose brick is not bound occurs only while the progressive prefix is incomplete, and the plan adds "Once binding is complete, decision 4 guarantees the neighbour is bound". Since pass 2's remediation an unlit view binds with `Footprint::Cells`, so on a complete binding a reached face voxel's neighbour in a culled brick is routinely unbound and reads the centre sample. Decision 4 now guarantees the neighbour only for `Gradient`.
**Why it is wrong**: a false claim in a shader comment, an LLD and the plan (microscope section 3). It is the same coupling pass 3 D3 asked to name. The pixel is right today only because `shade_of` multiplies the facing term by diffuse 0, and these three sentences now tell a later reader, such as the gradient-magnitude opacity the plan lists as a non-goal, that the fallback is transient when it is not.
**Evidence**: `tests/select.rs:610` keeps `[2,0,0]` alone for a box reaching cell 128, whose neighbour 127 lies in brick 1. Probe 4's unlit edge view reports 1 of 1 bricks bound with the hull on cell 63, whose +x neighbour lies in brick 1.
**Scope and regression**: prose only, no pixel affected. Say the fallback also covers a culled neighbour under the cell footprint at diffuse 0, or delete the "only happens" clause in each of the three places.

### D2, the plan's state table says a staging refusal rebinds and restores uniforms

**Where**: `.claude/plans/F-296-design.md:67`, and the same refusal wording at `:68`.
**What**: "A staging or presentation refusal rebinds `Cells`, restores the uniforms and keeps the unlit appearance." A staging refusal at `ray.rs:320-323` only settles and returns. It needs no rebind because `bind_volume_ray` validates before replacing the binding, and it restores no uniform because none was written yet. Only the presentation refusal at `ray.rs:350-370` rebinds and restores.
**Why it is wrong**: a false sentence in the table pass 3 D2 asked for, describing a mechanism the code does not run (microscope section 3). The preserved state the row names is correct.
**Evidence**: `ray.rs:303-323` and `:350-370` read, `graph.rs:4295-4370` read for the bind's validate-then-replace order.
**Scope and regression**: plan prose only. Split the cell: a capacity or staging refusal changes nothing, and a presentation refusal rebinds the previous footprint and restores the uniforms.

## Smells

None.

## Nitpicks

- **N1** (carried from pass 1) `examples/folder-viewer/tests/browser/volume-ray.mjs:1176-1178`. The comment still says both seams stay visible, and line 1178 is 117 columns among wrapped lines.
- **N5** (carried from pass 3) `.claude/plans/F-296-design.md:84-85`. AC7 still sits between AC5 and AC6.
- **N7** (carried from pass 3) `crates/ocelli-wasm/src/volume/ray.rs:303-335`. The rebind still stages and can upload before the surface and held-camera checks, so a change that will refuse `ray-not-presented` uploads first and relies on the settle.
- **N8** `.claude/plans/F-296-design.md:103` and `:30`. "The appearance rebind reuses the worker's F-120 selection buffers" is true for the keys, but the rebind's `stage_ready_bricks` (`ray.rs:816-824`) allocates its `bricks` and `flags` vectors, as F-120's camera rebind does. It is outside the frame loop, so "none" stands. Line 30 says the clip-face difference "is raised to the operator", and F-297 is now committed at HEAD for it, so the line could name it.

## Closure of pass 3

| Pass 3 finding | Status | Evidence |
|----------------|--------|----------|
| D1 stale chip after a diffuse rebind | Closed | probe 4 title and counts equal a fresh draw after on and after reset, vitest and `raySeams` red with the redraw removed |
| D2 four stale plan sections | Closed, with new D2 on the rewritten table | Scope, Ownership, Approach and boundary row now match the code, the state table's staging clause does not |
| D3 "an unlit ray reads no neighbour" | Closed, with new D1 on adjacent prose | `select.rs`, `ray_appearance.rs`, the select test and plan decision 4 now name `shade_of`'s diffuse-0 coupling |
| S1 restore after a refused footprint change untested | Closed | `raySeams` red with `restore_binding` removed, 65 against 38 |
| N1 browser seam comment and wide line | Open, nitpick | unchanged |
| N5 AC7 order | Open, nitpick | unchanged |
| N6 107-column doc line in `select.rs` | Closed | rewrapped, no line in `select.rs` above 100 columns |
| N7 staging before the surface check, `rayCulling` timeout message | Open, nitpick | unchanged |

## Verified clean

- The page handler's crossing test compares the worker's reported `f32` diffuse against 0, the same comparison `RayAppearance::footprint` makes, so the page and worker cannot disagree on a crossing. `wasLit` reads the last applied reply, and a null appearance maps to unlit, matching the worker's default and both resets at `volume.rs:2706` and `:3398`, which the page mirrors by clearing its appearance on a new generation and on leaving the cell.
- A refused reply never redraws (`applied` guards it), and the cell leaving 3D skips the redraw, the next entry drawing fresh facts.
- The redraw's worker path: no upload, no submission, truthful resident, total and readout, as observed.
- Shader `neighbour_stored`, `stored_difference` and `shade_of` re-read. At diffuse 0 the pixel does not depend on any neighbour, so AC3's byte-identical claim holds.
- README, `use.html` and `more.html` state no neighbour or footprint rule. `use.html:1011` "If an edit is refused, the cell keeps the last applied settings and picture" held for the refused diffuse-off change in `raySeams`.
- Boundary and tier: no wasm-bindgen outside `ocelli-wasm`, no pixels across the boundary, no `unsafe`, no allocation added to the frame path. Tier C still has no volume ray.

## Limitations and handoff

- Tier B was not run. All browser evidence is tier A on one adapter with 46 slots.
- The probe is a scratch copy of the staged test with absolute imports, evidence for this pass only.
- Latency was not re-measured. The plan's 0.80 ms is a prior receipt on an earlier tree.
- Next owner: implementation corrects D1 and D2, both prose. A fresh independent pass then reviews the changed material.
