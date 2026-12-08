# F-296 review, pass 5

**Reviewed**: staged tree `e588885f99460da7589865830be8fe8576ea879e` (confirmed with `git write-tree` before and after the pass) against HEAD `d95f1ba0`. Remediation range `git diff fd0b8459fbfae7744943a15dfc6eb05d87d2f900 e588885f99460da7589865830be8fe8576ea879e`, prose only: `crates/ocelli-render/shaders/raycast.wgsl:186-189`, `docs/lld/render-graph.md:346-349`, and `.claude/plans/F-296-design.md` decision 3 (`:40`), the state table (`:67-68`) and the boundary row (`:103`), plus the pass 4 review file. No unstaged paths at the start of the pass.
**Author / reviewer**: author is the implementing agent of F-296. Reviewer is an independent subagent that wrote none of the change, its design, its remediations or the four earlier reviews.
**Result**: 0 defects, 0 smells, 6 nitpicks

## Acceptance challenged

- **Pass 4 D1, the corrected fallback sentence.** Three claims in each of the three places were checked against the code. (1) An unbound neighbour brick reads the centre sample: `neighbour_stored` returns `centre` when `slot_for` is negative (`raycast.wgsl:204-207`). (2) At diffuse 0 the neighbour cannot change the shade: `shade_of` (`:228-238`) returns `ambient + diffuse * max(0, facing)`, and `facing` is finite because stored samples are finite and the zero-length case returns early, so diffuse 0 yields exactly `ambient`. (3) With diffuse above 0 the fallback is reached only while the binding prefix is incomplete. The one other route that could produce an unbound neighbour on a complete prefix is a partially landed volume, because `visible_keys` (`ray.rs:773-776`) keeps only ready bricks and the page's `Volume bricks n of m` chip reads resident against total. That route is not reachable: the only `Residency` construction (`volume.rs:2581`) places every slice of `volume.order`, a permutation of `0..dims[2]`, and any failure refuses the whole construct, so a residency volume is always complete. The sentence holds.
- **Composition, the fallback against the footprint.** Independently derived mutation: `neighbour_stored`'s unbound branch changed from `return centre` to `return 0.0`, the pre-F-296 value. `ray_gradient`, `ray_selection` and `raycast` all stayed green on the real adapter. That is consistent with the corrected prose, since no native case reaches the fallback on a complete `Gradient` binding (the lit culled-against-full golden in `ray_selection` would differ otherwise) and the unlit cases are inert at diffuse 0. It also shows no native test pins decision 3's value, see N10.
- **Pass 4 D2, the state table.** Both rows now say a capacity or staging refusal changes nothing and settles any upload, and only a presentation refusal rebinds and restores. Traced in `change_ray_appearance` (`ray.rs:293-370`). A capacity refusal comes from `plan_binding` (`lod.rs:39-47`) inside the staging closure before `stage_ready_bricks`. A staging refusal from `upload_brick` leaves the binding alone, because a key is uploaded only when it has no texture, so `drop_ray_bound_to` cannot drop the held ray. A staging refusal from `bind_volume_ray` happens before any replacement, since every check in `graph.rs:4295-4440` (admission, slots, viewport, steps, capacity, brick textures and formats, route, residency features and row width) precedes the first texture and buffer creation and the slot assignment. Both staging routes call `settle_ray_bricks` and return before `with_volume_surface_row`, so `set_ray_appearance` never ran. The presentation route rebinds `previous.footprint()` through `restore_binding` with `rebound` true, then writes `previous` back to the uniforms. The table matches the code.
- **Pass 4 N8, the boundary row.** `change_ray_appearance` selects into `self.ray_keys[0]`, and `stage_ready_bricks` (`ray.rs:816-824`) allocates `bricks` and `flags` per call, the same as the camera path at `ray.rs:885`. It runs on an appearance change, outside the frame loop. True, with the wording residual in N8.
- **The page's crossing redraw**, re-read: `wasLit` from the last applied reply, a redraw only on an applied reply that crosses 0 in ray mode. The vitest case passes and pass 4's mutations of it are prior receipts.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `bin/ocelli.sh test ocelli-volume` | tree e588885f | now | 0 |
| `bin/ocelli.sh cargo test -p ocelli-wasm --features volume-worker --lib` | tree e588885f | now | 0, 280 passed, 21 ignored |
| `bin/ocelli.sh gate gpu` | tree e588885f, real adapter | now | 0, ALL GREEN, log shows `ray_gradient`'s two cases, `ray_selection` and `raycast` ran |
| `bin/ocelli.sh clippy` for ocelli-volume, ocelli-render, ocelli-wasm, and `cargo clippy -p ocelli-wasm --target wasm32-unknown-unknown --features volume-worker --all-targets -- -D warnings` | tree e588885f | now | 0 each |
| `npx vitest run examples/folder-viewer/src/page-volume.test.ts` | tree e588885f | now | 0, 135 passed |
| `bin/ocelli.sh test ocelli-render --test ray_gradient`, `ray_selection`, `raycast`, each `-- --include-ignored --test-threads=1`, with the unbound fallback mutated to `return 0.0` | mutated `raycast.wgsl` | now | 0 each, 2, 2 and 42 passed |
| Browser `volume-ray.mjs`, tier A | not run, the remediation is prose and no finding needed it | prior receipt, pass 4 on tree fd0b8459 | 0 |
| Tier B browser, latency | not run | prior receipts only | see Limitations |

`raycast.wgsl` had an empty `git diff` before the mutation and after `git checkout --`. Logs are in `scratchpad/review-f296-p5/`.

## Defects

None.

## Smells

None.

## Nitpicks

- **N1** (carried from pass 1) `examples/folder-viewer/tests/browser/volume-ray.mjs:1176-1178`. The comment still says both seams stay visible, and line 1178 is 117 columns among wrapped lines.
- **N5** (carried from pass 3) `.claude/plans/F-296-design.md:84-85`. AC7 still sits between AC5 and AC6.
- **N7** (carried from pass 3) `crates/ocelli-wasm/src/volume/ray.rs:303-335`. The rebind still stages and can upload before the surface and held-camera checks, so a change that will refuse `ray-not-presented` uploads first and relies on the settle.
- **N8** (carried from pass 4, partly closed) `.claude/plans/F-296-design.md:30` still says the clip-face difference "is raised to the operator" although F-297 now carries it. `:103` calls `bricks` and `flags` "its key lists", and `flags` is a per-step residency row, not keys.
- **N9** `crates/ocelli-render/shaders/raycast.wgsl:188` is 118 columns and `docs/lld/render-graph.md:349` is 114, each the remediation's last sentence joined to the next without a rewrap.
- **N10** `crates/ocelli-render/shaders/raycast.wgsl:204-207`. Decision 3's centre fallback is not pinned by any test: with it reverted to `return 0.0` every native GPU case stays green. Not blocking, because no AC or listed mutation claims it and it is observable only during a lit progressive load, but a later edit could bring back progressive-load seams silently. A one-pixel lit case on an incomplete prefix, or AC5's margin-removed `0.44721` turned into an assertion, would pin it.

## Closure of pass 4

| Pass 4 finding | Status | Evidence |
|----------------|--------|----------|
| D1 "only while the prefix is incomplete" false under the cell footprint | Closed | all three sites now scope the claim to diffuse above 0 and name the diffuse 0 case, checked against `shade_of`, `neighbour_stored` and the complete-residency construct |
| D2 state table says a staging refusal rebinds and restores | Closed | both rows split, matching `ray.rs:313-323` and `:350-370` and `bind_volume_ray`'s validate-before-replace order |
| N1 browser seam comment and wide line | Open, nitpick | unchanged |
| N5 AC7 order | Open, nitpick | unchanged |
| N7 staging before the surface check | Open, nitpick | unchanged |
| N8 boundary row and the operator line | Partly closed | boundary row now names the allocation, line 30 unchanged, wording residual above |

## Verified clean

- The remediation diff is exactly the three prose sites, the plan's table and boundary row, and the pass 4 file. No code changed since pass 4, so pass 4's executed browser and mutation receipts still describe the code.
- `change_ray_appearance`'s refusal routes: capacity, upload, bind and presentation, each traced to where it returns and what it leaves bound and written.
- `bind_volume_ray` validates every refusable condition before creating any GPU object or replacing the slot's ray.
- A worker residency's volume is always complete, so the partial-volume branch of `visible_keys` cannot make a complete lit binding read the fallback.
- At diffuse 0 `shade_of` is exactly `ambient` for any finite gradient.
- README, `use.html` and `more.html` state no neighbour, fallback or footprint rule, so the remediation leaves none of them stale.
- Boundary and tier: no `wasm-bindgen` outside `ocelli-wasm`, no pixels across the boundary, no `unsafe`, no allocation added to the frame path. Tier C still has no volume ray.

## Limitations and handoff

- Tier B was not run. GPU evidence is this host's adapter through the native tests and `gate gpu`.
- The browser case was not re-run on this tree. The remediation is prose only, and pass 4 ran it on fd0b8459, whose code equals this tree's.
- Latency was not re-measured. The plan's 0.80 ms is a prior receipt.
- This is a clean bounded pass for the F-296 staged tree. It is not sprint verification, which remains `gate --sprint` at sprint end.
