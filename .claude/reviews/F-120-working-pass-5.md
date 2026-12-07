# F-120 review, pass 5

**Reviewed**: staged tree `6328c6fdfe68164ee629d194bb2dc89fe7d2b643` against HEAD `39612994`, confirmed with `git write-tree` at the start and the end. The pass 4 remediation is `git diff fc27da4ae0de520c23637638d2d9db2a00f992fb 6328c6fdfe68164ee629d194bb2dc89fe7d2b643` (plan, `graph.rs`, `ray.rs` and the pass 4 review), read in full. The whole staged F-120 diff was scanned again for material passes 1 to 4 did not examine. No unstaged paths existed during the pass. No tracked file was mutated in this pass.
**Author / reviewer**: author is another Claude session, which wrote the code and all four remediations. Reviewer is an independent Claude subagent that wrote none of it and did not write passes 1 to 4. Both are the same model family, which is the independence limitation.
**Result**: 0 defects, 0 smells, 4 nitpicks

## Acceptance challenged

- **Pass 4 D1 through every route that uploads, drops a row or loses a binding.** Uploads happen only in `stage_ready_bricks` (`ray.rs:725`), called from `stage_ray` (`ray.rs:808`) and `restore_binding` (`ray.rs:880`), both reached only through `prepare_ray` or `finish_ray`. `prepare_ray` has two callers. `volume_draw_rays` settles every touched residency after the last row (`ray.rs:179` to `181`). `reshow_ray` (`ray.rs:564` to `576`) now calls `reshow_ray_once` and settles whatever it returns, so a `?` exit in `prepare_ray` no longer skips the settle. `volume_drop_ray_row_in_frame` has exactly the two callers inside that chain (`ray.rs:479`, `518`). Every other row removal releases unbound textures itself: `volume_release_ray_row` (`canvas.rs:714`, used by cell release `volume.rs:2702` and the rebinds at `3399`, `3833`, `4427`) and canvas re-attach (`canvas.rs:2010` to `2011`). The recovery rebuild removal at `canvas.rs:1659` runs on a graph whose bricks the device loss cleared (`graph.rs:6122`). `change_ray_appearance` uploads nothing. Residency removal (`volume.rs:2743`) and eviction (`volume.rs:2883`) happen only after the last hold is released, by which point the cell's row went through `volume_release_ray_row`, and a settle that found no row binding the residency had already released every texture. No remaining route leaves an upload without an owner.
- **The settle id is the row id.** `reshow_ray` and the frame route settle `VolumeId(handle)`, and `open_row` and `visible_keys` key by `VolumeId(residency.id)`. `fit_ray_camera` refuses `UnknownResidency` unless `residency.id == u64::from(handle)`, so the two are the same volume whenever an upload happened.
- **Resize route after the D1 change.** `volume.rs:8190` and `8199` may call `reshow_ray` twice, so the settle can run twice. The row there is a held ray, `stage_ray` or `finish_ray` restores its binding before the settle, and a second settle on an unchanged graph releases nothing. Harmless.
- **Composition, no non-ray consumer of the graph's brick store.** `settle_volume_ray_bricks` with no binding row releases every texture of the volume, which would be wrong if a plane, slab or solid row read the same store. `self.bricks` is read only at `graph.rs:4379`, `4397` and `4489`, all inside the ray binding path, and the wasm crate calls neither `sync_volume` nor `upload_brick` outside `ray.rs`. So "no ray row binds" is the same as "nothing reads".
- **The D3 bound, derived independently from `graph.rs:2163` to `2176`.** After a settle, either `held > slots` and the unbound are released, leaving exactly the union of bound keys, or `held <= slots` with a binding row and nothing is released, or no row binds and all go. In every case the residency holds at most `max(slots, union)`. `plan_binding` limits each row to the slots separately, so two rows can each bind up to the slots. A refused first entry whose uploads keep `held <= slots` while another row binds stays as culled textures, and one that pushes `held` above the slots is released. The new plan and rustdoc sentences say exactly this.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `git write-tree` | index | now, start and end | `6328c6fdfe68164ee629d194bb2dc89fe7d2b643` |
| `bin/ocelli.sh test ocelli-volume` | staged tree | now | 0, `select.rs` 14 passed, `pyramid.rs` 43 passed |
| `bin/ocelli.sh test ocelli-render --test ray_selection -- --include-ignored --test-threads=1` | staged tree, this Mac's adapter | now | 0, 2 passed, `culled_binding_draws_the_same_frame_as_the_full_binding` and `view_box_is_the_hull_of_the_rays` |
| `bin/ocelli.sh cargo test -p ocelli-wasm --features volume-worker --lib` | staged tree, host build | now | 0, 279 passed, 21 ignored |
| `bin/ocelli.sh clippy` on ocelli-volume, ocelli-render, ocelli-wasm | staged tree | now | 0 each |
| `npx vitest run` `page-volume.test.ts` and `volume-worker.test.ts` | staged tree | now | 0, 220 passed |
| `bin/ocelli.sh viewer-browser-prepare` then `OCELLI_F255_TIER=A node examples/folder-viewer/tests/browser/volume-ray.mjs` | staged tree, tier A, this Mac | now | 0 and 0. The physical WebGPU rebuild case recovered a ray (`rayFacts` ok, `lod` available), the late resize case restored and retried, "The 384-brick source exceeded 46 measured slots at zoom 8" and "Opened 64 bricks at zoom 2 with 38 in view under 46 slots, kept the view on a refused reset and a refused rebind, and released unbound bricks above the slot count" |
| Mutations of the settle rule | graph.rs | prior receipt, pass 4 | Both halves red, GPU test at `ray_selection.rs:502` and browser at `volume-ray.mjs:1252` |
| Code trace of the release and upload routes | `ray.rs`, `canvas.rs`, `volume.rs`, `graph.rs` lines named above | now | no orphan route found |
| Diff scan for ` as ` casts, `#[allow` and `unsafe` in added Rust | staged diff | now | none added. The two `allow(dead_code)` are `cfg_attr(not(wasm32))` on `lod` and `Residency::pyramid`, justified at the site |

## Defects

None.

## Smells

None.

## Nitpicks

- **N1**. Carried from pass 4 N1. The three `mprCapacityZoom = 0` clears are unobserved and no outcome depends on them.
- **N2**. Carried from pass 4 N2. AC8's end point takes the ray length from the hull under test, which cannot hide a culling error.
- **N3**. Carried from pass 4 N3. AC14's browser half has no case. The completion record should say so rather than claim it.
- **N4**. New. The pass 4 D1 fix has no test that would go red if the settle were moved back after the `?`. The recovery and resize routes are executed by the browser run above, but no assertion reads the residency's texture count after a refused reshow, and the worker exposes none. Pass 4 accepted a code fix without a regression as one remedy, the structure (`reshow_ray` wrapping `reshow_ray_once`) makes the regression unlikely, and the consequence is bounded memory held until the next touch of the residency, so it does not block.

## Pass 4 findings

| Pass 4 | Status | Evidence |
|--------|--------|----------|
| D1, recovery reshow refused in staging skips the settle | Closed | `ray.rs:564` to `576` settles on every outcome of `reshow_ray_once`. Every other upload, drop and removal route traced above settles or releases. Recovery and resize reshow executed in the browser run, exit 0. No regression test, see N4 |
| D2, `settle_volume_ray_bricks` carries another function's summary | Closed | `graph.rs:2140` to `2142` has `release_unused_volume_ray_bricks` with its own two-line doc, `graph.rs:2156` to `2163` has the settle with its own. No undocumented `pub fn` remains near them |
| D3, memory bound and first-entry release overstated | Closed | Plan decision 11 (`F-120-design.md:106`), Q1 (`F-120-design.md:295`) and the `settle_ray_bricks` rustdoc (`ray.rs:843` to `852`) match the derivation of `max(slots, union)` and the within-slots retention |
| N1, capacity zoom clears | Open, nitpick | Confirmed no outcome depends on them |
| N2, AC8 end point | Open, nitpick | Confirmed harmless for culling |
| N3, AC14 browser case | Open, nitpick | Confirmed native and worker coverage only |

## Verified clean

- **The pass 4 remediation in full**. Four files, the `graph.rs` hunk is a move of `release_unused_volume_ray_bricks` above the settle plus a narrowed settle doc, with no body change. The `ray.rs` hunk changes only where the settle runs and the rustdoc.
- **Every upload, row drop and row removal route**, listed under Acceptance challenged.
- **User-facing documents**. README, `use.html` and `more.html` make no memory-bound claim. Their culling, zoom 2, 4 and 8 retry, refusal and chip sentences match the browser run. `docs/lld/render-graph.md` states the settle mechanism and no bound, and matches the code.
- **Fresh look at material earlier passes named only briefly**. `lod.rs` `plan_binding`, readout words and `ensure_pyramid` budget and refusal retention. `view_box` half extents from pixel centres and the sphere radius in depth. `pyramid_shapes` gives the same levels as the replaced loop. `count_of` counts per volume. `visible_keys` binds the first ready brick on an empty selection, matching decision 13.

## Limitations and handoff

- N4: the recovery settle is executed but not asserted. No case refuses a recovery reshow after an upload, and two 3D cells on one residency were not opened, so the D3 bound rests on the code derivation.
- Tier B was not run. The plan records its pre-existing `appearancePeerRollback` failure. Tier C has no ray path and refuses `TierCUnavailable` before any upload.
- GPU and browser evidence are tier A on this Mac only.
- Reviewer scratch is under `review-p5/` in the session scratchpad. No tracked file was mutated, so no rebuild after a restore was needed. At the end `git write-tree` printed `6328c6fdfe68164ee629d194bb2dc89fe7d2b643` and `git status --short` showed the staged entries plus this untracked review file.
- This pass is a clean bounded review of the staged tree. It is not sprint verification, which still runs once at sprint end.
