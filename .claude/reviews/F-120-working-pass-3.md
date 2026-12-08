# F-120 review, pass 3

**Reviewed**: staged tree `40810285d1e315932716cdeebff3e46e7fbcbb41` against HEAD `39612994`, confirmed with `git write-tree` before the pass and after every mutation batch. The pass 2 remediation is `git diff 190e06745a21f957728d97208e206fa02bcaa19d 40810285d1e315932716cdeebff3e46e7fbcbb41`, reviewed in depth, and the whole staged F-120 diff was read again for what both earlier passes missed. Unstaged paths are not reviewed. None existed during the pass apart from the reviewer's temporary mutations, each restored.
**Author / reviewer**: author is another Claude session, which wrote the code and both remediations. Reviewer is an independent Claude subagent that wrote none of it and did not write pass 1 or pass 2. Both are the same model family, which is the independence limitation.
**Result**: 2 defects, 0 smells, 3 nitpicks

## Acceptance challenged

- **Pass 2 D3 fix through every brick release route.** Listed every caller of `release_unused_volume_ray_bricks` and `volume_release_ray_row`. Inside `volume_draw_rays` nothing releases before the sweep, which closes pass 2 D3. Then followed the textures a refused first entry leaves behind past the sweep, the cell leaving 3D and the residency being removed. Nothing ever releases them when the residency holds no more textures than the slots. See D1.
- **Pass 2 D1 fix through every route that resets the camera to the fit.** `volumeSetMode`, `volumeEnterCell` and `volumeLeaveCell` now clear `mprCapacityZoom`, and the sentence is gated on `reply.zoom === capacityZoom`. Checked the other fit sites (`page.html:7690`, `11523`, `11613`, `18641`, `20765`) against the guard. A fit reset during the retry window sends zoom 1, whose reply cannot equal a retry zoom of 2, 4 or 8, so the guard alone prevents a false sentence. `reply.zoom` is the worker's echoed `f64` request (`volume-worker.js:2177`), and no camera code clamps zoom, so a true retry zoom compares equal.
- **AC8's new end point, by mutation.** The end point is computed from the hull's own `half_z`, not the shader's ray length. Changing the uniform's ray length to 1.5 diameters leaves both `ray_selection` tests green. This is harmless for culling, because a ray past `+radius` leaves the enclosing sphere and samples nothing, so it is a nitpick, N2.
- **AC13's hand numbers.** Re-derived from the fixture in `volume-ray.mjs:336`. Pixel Spacing `0.8\1.2` is row spacing 0.8 mm and column spacing 1.2 mm, PS3.3 C.7.6.2.1.1. The width is `31 * 64 + 1 = 1985` columns, level 1 has `ceil(1985 / 2) = 993` and level 2 has 497. Column steps are `1.2 * 1985 / 993 = 2.399` mm and `1.2 * 1985 / 497 = 4.793` mm. At azimuth 0 and elevation 0 the slice edge projects to 0 and the row steps are smaller, so the column step decides. Level 1 is too coarse at 2.05 mm per pixel and fits at 4.1 mm, while level 2 does not fit at 4.1, so the comment's levels 0 and 1 follow. The 2.05 and 4.1 mm values were not observed directly, and the browser assertion is only `reset.lod.level > opened.lod.level`, which does not depend on them.
- **Plan prose against the tree after pass 1 S2.** Two rows still say `finish_ray` releases. See D2.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `bin/ocelli.sh test ocelli-volume` | staged tree | now | 0, `tests/select.rs` 14 passed |
| `bin/ocelli.sh test ocelli-render --test ray_selection -- --include-ignored --test-threads=1` | staged tree, real adapter on this Mac | now | 0, 2 passed, GPU AC10 included |
| `bin/ocelli.sh cargo test -p ocelli-wasm --features volume-worker --lib` | staged tree, host build | now | 0 |
| `bin/ocelli.sh clippy` on ocelli-volume, ocelli-render, ocelli-wasm | staged tree | now | 0 each |
| `npx vitest run` page-volume.test.ts and volume-worker.test.ts | staged tree | now | 0, 220 passed |
| Mutation: drop `&& reply.zoom === capacityZoom` | page.html | now | red, `does not report a stale capacity zoom on a later entry` only |
| Mutation: remove the three new `mprCapacityZoom = 0` clears, guard kept | page.html | now | green, 134 passed. See N1 |
| Mutation: radius and hull depth both `0.4 * diameter` | ray_camera.rs | now | red, `view_box_is_the_hull_of_the_rays` at the independent radius check, line 87 |
| Mutation: uniform ray length `diameter_mm * 1.5` | ray_camera.rs | now | green, both tests pass. See N2 |
| `viewer-browser-prepare` then `OCELLI_F255_TIER=A node .../volume-ray.mjs` | staged tree, rebuilt after every mutation was restored | now | 0. "Opened 64 bricks at zoom 2 with 38 in view under 46 slots, kept the view on a refused reset and a refused rebind" and "The 384-brick source exceeded 46 measured slots at zoom 8" |
| Code trace of every brick release route | `canvas.rs:714`, `724`, `753`, `2011`, `ray.rs:180`, `479`, `518`, `584`, `839`, `volume.rs:2702`, `2743`, `2883`, `3399`, `3833`, `4427`, `graph.rs:2142`, `6100` | now | D1 |

Every mutated file was confirmed clean with `git diff -- <file>` before the edit and after `git checkout -- <file>`.

## Defects

### D1, a refused first entry's uploaded bricks are never released when the residency fits the slots

**Where**: `crates/ocelli-wasm/src/volume/ray.rs:479` and `ray.rs:518` now call `volume_drop_ray_row_in_frame` (`crates/ocelli-wasm/src/canvas.rs:724`), which removes the row without releasing. The sweep at `ray.rs:839` to `846` releases only when `volume_brick_textures(volume) > slots`. Residency removal at `crates/ocelli-wasm/src/volume.rs:2743` and eviction at `volume.rs:2883` free no graph brick.
**What**: a first entry (`previous` is `None`) uploads its first visible brick in `stage_ready_bricks` (`plan_binding` gives `resident` 1 when nothing is held, `lod.rs:49`). If the entry is then refused, for example `ray-not-presented` at present, `RayCamera` from `set_volume_ray_camera` when the surface extent no longer matches, an appearance refusal in `stage_prepared_ray`, or a later brick's upload refusal, the row is dropped and its texture stays in `graph.bricks` under `VolumeId(residency.id)`. On a residency holding no more textures than the slots, the frame's sweep keeps it. The cell holds no ray, so leaving 3D finds nothing to release (`volume.rs:2702` is gated on `cell.ray.is_some()`, and `remove_ray_row` returns early when `row.ray` is `None`). Releasing the series removes the residency without touching the graph. Residency ids increase (`volume.rs:2613`), so no later call names that `VolumeId` again. The textures stay until device loss clears the graph (`graph.rs:6100`). At HEAD and at the pass 2 tree, the same refusal called `volume_release_ray_row`, which released them at once.
**Why it is wrong**: GPU memory that nothing owns and nothing can free, introduced by this remediation. Plan decision 11 says leaving 3D "still releases every texture no row binds, as before this story", and before this story a refused first entry left no texture behind. The `volume_drop_ray_row_in_frame` rustdoc says the textures "stay for the frame's `release_above_slots` sweep", and that sweep never releases them on a residency within the slots. HLD section 8's one budget assumes GPU residency that is either accounted or released.
**Evidence**: code trace through the lines above. Not executed. No export reports `volume_brick_textures`, and no browser case refuses a first entry after its upload. The browser run's refusals are a held-view `ray-not-presented` and a pre-upload `ray-capacity`, neither of which reaches this path.
**Scope and regression**: one brick texture per affected residency, which is 512 KiB for a 64 voxel U16 brick, held for the session. Triggers are refusals after upload on a first entry, which are rare but reachable through the real caller. Present on the staged tree only. Possible fixes are to release a residency's graph bricks when the residency is removed or evicted, or to have the sweep release unconditionally for a residency whose first entry was dropped in the frame, which is safe after the last row. The smallest regression is a worker or browser case that arms the existing `ocelli-f255-resize-control` refusal before a first 3D entry and then shows the uploaded brick released, through a re-entry's `brickUploads` or a test-only texture count.

### D2, the plan still says `finish_ray` releases unbound textures after commit

**Where**: `.claude/plans/F-120-design.md:187` (consumer map row `finish_ray | release_unused_volume_ray_bricks | Owns decision 11, only after commit`), `F-120-design.md:239` ("`finish_ray` releases unbound textures after commit") and `F-120-design.md:295` ("release after commit (decision 11), so GPU memory is bounded by the bound set")
**What**: since pass 1 S2, `finish_ray` calls no release. The release is `release_above_slots` after every row of the frame, only above the slot count, and memory under camera changes is bounded by the slots, not by the bound set. Decision 11 at line 106 and the state table at line 210 say so. These three sentences contradict them and the code. Neither earlier pass reported them.
**Why it is wrong**: microscope section 3. The plan is what `/complete-feature` writes the LLD from, and the consumer map is the row a later reader uses to find the release owner.
**Evidence**: `grep -n "release_unused_volume_ray_bricks" crates/ocelli-wasm/src/volume/ray.rs` shows the only call at line 843, inside `release_above_slots`. `finish_ray` at `ray.rs:484` to `523` has none.
**Scope and regression**: prose only. Point the consumer row and step 3 at `release_above_slots` after the frame, and say the slot count where line 295 says the bound set, or mark line 295 as the original answer that decision 11 later amended.

## Smells

None.

## Nitpicks

- **N1**. The three `mprCapacityZoom = 0` clears added for pass 2 D1 are not observed by any test. Removing all three leaves every vitest case green, because the zoom-equality guard alone prevents the false sentence. They are harmless defence in depth. A test that leaves the cell during a retry and checks the field would pin them, or they could go.
- **N2**. AC8's new end point is `first_voxel + direction_per_mm * 2 * half_z`, which takes the ray length from the hull under test, not from the uniform the shader walks (`ray_camera.rs:265`, `first.w`). Making the uniform's length 1.5 diameters leaves the test green. For culling this is harmless, because every sample past `+radius` is outside the enclosing sphere. AC8's wording about the end point is satisfied only for rays of length `2 * half_z`.
- **N3**. Pass 2 N2's AC14 half remains. No browser case shows a pyramid refusal leaving the ray drawing with culling. Page and native tests cover the arithmetic.

## Pass 2 findings

| Pass 2 | Status | Evidence |
|--------|--------|----------|
| D1, stale capacity zoom | Closed | Dropping the zoom-equality guard turns the new vitest case red. All fit resets checked against the guard. The clears are untested, see N1 |
| D2, README "widest view" | Closed | README and the page comment name zoom 2, 4 and 8 and the refusal, matching `volumeRayReply` and the browser run, which opened at zoom 2 and refused at zoom 8 |
| D3, mid-frame release | Closed, with new D1 | No release inside `volume_draw_rays` before the sweep. Leaving 3D outside a frame still releases through `volume_release_ray_row` at `volume.rs:2702`, `3399`, `3833` and `4427`. The no-release drop orphans a refused first entry's uploads, see D1 |
| N1, refusal level in the browser | Closed | `volume-ray.mjs:1162` to `1166` asserts `lod.state` `available` and "Level N is selected" on the zoom 8 refusal, and the run passes |
| N2, AC8, AC13, AC14 | Partly closed | AC13 asserts the full view's level is coarser, with hand numbers re-derived above. AC8 checks one end point, see N2. AC14 has no browser case, see N3 |

## Verified clean

- **In-frame release ordering**. `stage_prepared_ray` and `finish_ray` call only `volume_drop_ray_row_in_frame`. `restore_binding` releases nothing. The sweep runs after the last row of `volume_draw_rays` and after `reshow_ray`'s single row. `with_volume_graph` in the sweep still resolves a viewport whose ray row was dropped, because it uses the plane row's id. `canvas.rs:2011` releases only on a canvas re-attach, a separate export that cannot interleave with `volume_draw_rays`, which is one synchronous call.
- **`remove_ray_row`**. Both wrappers share the surface move back to the plane row and the `graph.remove`, and differ only in the release. `volume_release_ray_row` keeps its old behaviour for every caller outside the frame.
- **Page retry**. `volumeRayReply` reads and clears `mprCapacityZoom` before any branch. A retry re-arms it, and the sentence is shown at most once per entry. A refused zoom 8 entry leaves the cell or restores the plane and shows the "Even at zoom 8" sentence with the level, which the browser case now asserts.
- **User-facing documents**. README, `use.html` and `more.html` match the page and the run: retry at 2, 4 and 8, refusal past zoom 8, held-view `ray-capacity` with the level named, and level 0 still drawn.
- **`docs/lld/render-graph.md`**. The reworded paragraph matches the code for a residency that has a ray row. It does not mention D1's case.
- **Fresh read of `select.rs`**. Brick box in level 0 index through `level_centre` with the guard on both faces, fifteen-axis test with strict `>`, level rule `<=` with the lower index on a tie, and NaN spacing refused. Nothing new beyond what pass 1 and pass 2 recorded.

## Limitations and handoff

- D1 is a code trace and was not executed. The worker exposes no texture count and no case refuses a first entry after upload.
- Tier B was not run. The plan records its pre-existing `appearancePeerRollback` failure.
- No two-cell case exists, so pass 2 D3's original trigger was checked by trace, not replayed through the real caller.
- The 2.05 and 4.1 mm per pixel values in the AC13 comment were not observed in the run. The assertion does not depend on them.
- Reviewer scratch is under `review-p3/` in the session scratchpad. After the pass `git write-tree` printed `40810285d1e315932716cdeebff3e46e7fbcbb41` and `git status --short` showed the staged entries only, plus this untracked review file.
- Next owner: the author remediates D1 and D2, then a fresh independent pass reviews the changed material.
