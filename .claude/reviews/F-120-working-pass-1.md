# F-120 review, pass 1

**Reviewed**: staged tree `37c00769f531125028542b21038a1eb7261f8b17` against HEAD `07319b2a`, 21 files, confirmed with `git write-tree` before and after the pass. Unstaged paths are not reviewed. During the pass the author session made unstaged edits to `docs/sprints/BACKLOG.md`, `docs/sprints/SPRINT_PLAN.md`, `docs/sprints/CURRENT_SPRINT.md`, `docs/sprints/allocation.json` and an untracked `.claude/plans/F-296-design.md` (F-296, operator added). None of those is in this review and none was touched.
**Author / reviewer**: author is another Claude session. Reviewer is an independent Claude subagent that wrote none of the F-120 code. Both are the same model family, which is the independence limitation.
**Result**: 3 defects, 2 smells, 4 nitpicks

## Acceptance challenged

- **AC10, decision 8 ("Level 0 culling changes which textures are bound and never a pixel")**. Challenged with an independently derived camera whose last pixel column lies 1.0e-5 voxel short of a brick face in `f64`, which the shader's `f32` start position rounds onto the face. The selector culls the far brick, the shader reads it, and the culled frame differs from the full frame. Reproduced on the real adapter. See D1.
- **AC11 and the user-facing documents ("zoom in to draw")**. Traced the showcase's real input path. A fitted entry that refuses `ray-capacity` leaves 3D mode and the wheel zoom needs ray facts, so no user gesture reaches the zoomed state the browser case sets programmatically. See D2.
- **AC12**. Looked for any test that refuses a candidate whose binding differs from the held one. None exists. See D3.
- **Decision 4, the fifteen-axis test**. Derived an edge-edge case by vertex enumeration in Python, independent of the code's `reach` formula: a rod along `(1,-1,1)/sqrt 3` next to brick `[0,0,0]`'s outer z edge, separated only by `z x u`. The selector agrees (kept at offset 0.2 mm, culled at 1.0 mm). Removing the nine cross axes fails this case and passes every committed test. See S1.
- **AC1, AC3, AC4, AC5, AC8** challenged by mutation, all red as the plan says. See the Evidence table.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `bin/ocelli.sh test ocelli-volume` | staged tree | now | 0, select.rs 10 passed, pyramid.rs 43 passed |
| `bin/ocelli.sh test ocelli-render --test ray_selection -- --include-ignored --test-threads=1` | staged tree, real adapter on this Mac | now | 0, 2 passed including the GPU AC10 case |
| AC10 case plus camera `(0, 0, [-117.24198, 0], 1)`, temporary edit restored with `git checkout` | ray_selection.rs, the f32 boundary camera from `review-p1/f32probe.py` | now | 101, `culled frame differs at camera 0 0 [-117.24198, 0.0] 1` |
| AC10 case plus control camera `(0, 0, [-117.33, 0], 1)` | same, gap 0.1 voxel | now | 0, identical frames |
| `bin/ocelli.sh cargo test -p ocelli-wasm --features volume-worker --lib` | staged tree, host build | now | 0, 279 passed, lod tests and three readout tests included |
| `bin/ocelli.sh clippy` on ocelli-volume, ocelli-render, ocelli-wasm | staged tree | now | 0 each |
| `npx vitest run` page-volume.test.ts and volume-worker.test.ts | staged tree | now | 0, 216 passed |
| Mutation `size <= pixel` to `<` | select.rs | now | red, AC1 and AC2 |
| Mutation one-cell margin on brick half extent | select.rs | now | red, AC3 and AC5 |
| Mutation `>` to `>=` in `apart` | select.rs | now | red, AC3 touching |
| Mutation identity direction in `columns` | select.rs | now | red, both AC4 tests |
| Mutation `c * spacing_k` instead of `level_centre` | select.rs | now | red, AC5 |
| Mutations: drop the brick term from the cross-axis reach, drop the view term from the cross-axis reach, drop the brick term from the view-axis reach | select.rs | now | red, 6, 5 and 6 tests failing |
| Mutation remove the nine cross axes | select.rs | now | **green**, every test passes |
| Mutation remove the three view axes, then separately the three brick axes | select.rs | now | **green** both |
| Mutation tie rule `size > held` to `>=` | select.rs | now | **green** |
| Reviewer edge-edge probe appended to tests/select.rs, clean then with cross axes removed | temporary, restored | now | clean 0, mutated 101 (`left: [[0, 0, 0]] right: []`) |
| Mutation `(w - 1)` to `w` and depth half extent to 0 | ray_camera.rs | now | red, AC8 |
| `volume-ray.mjs` on tier A | author's run | prior receipt, not repeated | exit 0 reported by the author |

Every mutated file was confirmed clean with `git diff -- <file>` before the edit and after `git checkout -- <file>`. `git write-tree` printed `37c00769f531125028542b21038a1eb7261f8b17` after every batch.

## Defects

### D1, a culled brick is read by the shader at an f32 boundary

**Where**: `crates/ocelli-volume/src/select.rs:263`, with the AC10 camera list at `crates/ocelli-render/tests/ray_selection.rs:400`
**What**: the selector is exact in `f64` and excludes a brick on any strictly positive gap. The shader computes the ray start in `f32` (`raycast.wgsl:316`, `camera.first + pixel * camera.column`) and picks the voxel with `floor(start + 0.5)`. When the last pixel centre lies within `f32` rounding of a brick face, `f64` puts it short of the face and `f32` puts it on the face, so the ray walks the culled brick's column and `voxel_sample` returns zero for it. For the AC10 volume (`[130, 130, 64]`, U16, edge 64) at azimuth 0, elevation 0, zoom 1, pan `[-117.24198, 0]` mm, the exact hull edge is index 63.49999, brick column 1 starts at 63.5, and the `f32` start is exactly 63.5. A Python emulation of the uniform's `f32` arithmetic, with and without FMA, finds a window of about 1.4e-5 voxel per face where this happens.
**Why it is wrong**: plan decision 8 and the AC10 row promise that culling "changes which textures are bound and never a pixel". `CLAUDE.md` names the quietly wrong pixel as the dangerous defect, and this one is a whole pixel column missing a brick's samples under an ordinary pan. The AC10 row also lists "a pan that puts a brick boundary on the hull edge", and none of the four cameras in the test does (the zoomed camera's x hull is index -12.3 to 52.4, nowhere near 63.5).
**Evidence**: the AC10 test with the camera above added fails with `culled frame differs at camera 0 0 [-117.24198, 0.0] 1`. The same test with pan `-117.33` mm (gap 0.1 voxel) passes. Both runs on this Mac's adapter, test file restored afterwards.
**Scope and regression**: every ray on tier A and B whose lateral hull face lands within `f32` rounding of a brick face, under any pan or zoom. Present in the staged tree. The smallest regression is the near-miss camera above added to the AC10 list. A fix keeps a brick whose gap is below a tolerance bounding the shader's `f32` position error. A tolerance of that size spends no slot except at a face, so AC3's quarter-voxel row still holds. Decision 3's rustdoc then needs the tolerance stated beside the margin coupling.

### D2, the "zoom in to draw" workflow cannot be reached by a user

**Where**: `examples/folder-viewer/src/page.html:23363`, `README.md:25`, `examples/folder-viewer/src/use.html:1009`, `examples/folder-viewer/src/more.html:593`, with the gating lines at `page.html:12358`, `page.html:21707`, `page.html:21810` and the test workaround at `examples/folder-viewer/tests/browser/volume-ray.mjs:1189`
**What**: a volume whose grid exceeds the slots sees every brick at the fitted view, so its 3D entry refuses `ray-capacity`. Entering 3D always resets the controls to the fit (`if (mode === "ray") vp.mprRayControls = volumeRayFit()`). The refusal reply restores the previous plane through `volumeRefusalRestore` or leaves the cell through `volumeLeaveCell`, so `mprMode` is no longer `"ray"`. The wheel zoom acts only when `vp.mprMode === "ray"` and `vp.mprRayFacts` is set (`page.html:12358`), and `mprRayFacts` is null before a first ray draws. No gesture produces a zoomed first request. The browser case reaches the zoomed state only by calling `volumeSetRayControls(viewports[0], { zoom: 6 })` from `page.evaluate` in the same task as the mode change, which its own comment calls out.
**Why it is wrong**: the refusal sentence tells the user "Zoom in to draw.", use.html says "Zoom in until fewer bricks are in view and the volume draws", README says "zooming in draws a volume too large for the device at full view", and the capability matrix says the same. The `allocation.json` note quoted in the plan requires a user-facing capability to ship as a real workflow in the showcase. These four sentences describe a workflow the showcase does not have, which is the false-prose class microscope section 3 names.
**Evidence**: code trace of the four lines above. Not run in a browser this pass.
**Scope and regression**: every user of a volume larger than the slot count, the case AC11 exists for. Either give the page a real route to a zoomed first ray (for example keep the refused entry in 3D with the wheel enabled, or let the user pick an initial zoom) and drive it in `rayCulling` with real wheel input, or remove the four claims.

### D3, AC12 has no test and the rebound restore path is unexercised

**Where**: `crates/ocelli-wasm/src/volume/ray.rs:841` (`restore_binding`) and the `rebound` refusal paths at `ray.rs:798`, `ray.rs:832` and `ray.rs:526`
**What**: AC12 requires a worker test where "a camera refused after staging restores the held binding and camera, releases nothing the held binding uses, and the next valid camera draws". The plan's mutation list names "release before commit (AC12)". No test in the diff does this. `lod::tests` covers only `plan_binding`, the readout tests cover only the pyramid, and the browser refusal cases (`rayResizeRollback`, the appearance refusals) run on a volume at a fitted view where the candidate and held key sets are equal, so `rebound` is false and the new recompute-and-rebind branch never runs.
**Why it is wrong**: microscope section 4. The branch is new F-120 code that recomputes the held key set from the held camera and rebinds it, and no test reaches it. The plan's own mutation for AC12 cannot go red.
**Evidence**: search of the staged diff and `volume-ray.mjs` for a refused candidate with a changed binding. No mutation was run because no test could observe one.
**Scope and regression**: any refused pan or zoom that changed the bound set, the path S2 also depends on. The smallest regression is a browser or worker case that zooms in (binding changes), forces a late refusal such as the existing resize rollback, and asserts the held frame, the held key count and the next valid camera.

## Smells

### S1, the separating-axis test is only verified in the dropping direction

**Where**: `crates/ocelli-volume/src/select.rs:265` to `select.rs:273`
**What**: removing the nine cross-product axes leaves all ten selector tests green. So does removing the three view axes, or the three brick axes. Mutations that make an axis drop a brick are caught, so the suite proves no visible brick is lost but not that an invisible one is excluded.
**Mechanism**: the plan rejected plane-versus-corner culling because it "keeps bricks that only a separating edge axis excludes". A later simplification to face axes would go green while raising the visible count, which moves the `ray-capacity` threshold in AC11 and spends slots, and nothing reports it.
**Evidence and regression**: the reviewer's edge-edge case, derived by vertex enumeration in `review-p1/edge.py`: volume `[128, 128, 64]` at 1 mm, identity, view axes `v = (0.2113, 0.7887, 0.5774)`, `w = (-0.7887, -0.2113, 0.5774)`, `u = (0.5774, -0.5774, 0.5774)`, half extents `[0.2, 0.2, 20]`, centre `(-0.5, -0.5, 30) - d (1, 1, 0) / sqrt 2`. With `d = 0.2` the selection is `[[0, 0, 0]]`, with `d = 1.0` it is empty, and only axis `z x u` separates. The selector agrees on both. With the cross axes removed the `d = 1.0` case fails. Adding this case, and one view-axis-only case, closes the smell.

### S2, a commit can release another row's held textures before that row's refusal

**Where**: `crates/ocelli-wasm/src/volume/ray.rs:491` to `ray.rs:509`, the comment at `ray.rs:496`, and `ray.rs:857`
**What**: `volume_draw_rays` stages every row, ticks once, then finishes rows in order. When row A of a residency commits with `rebound` and the residency holds more textures than slots, A releases every texture no row binds. Row B of the same residency is already bound to its candidate, so B's held textures outside that candidate are released before B's own finish. If B is then refused, `restore_binding` must upload them again. Its `stage_ready_bricks` result is discarded, and when that upload fails the row keeps the candidate binding while `set_volume_ray_camera` puts back the held camera, so the held view draws with bricks missing.
**Mechanism**: the comment's "Nothing is released before commit, so a refused candidate restores from textures still held" holds for one row and is false for two rows sharing a residency in one frame, a layout the worker supports. Plausible, not reproduced. It needs two 3D cells on one large residency, a refusal of the second after the first commits, and an upload failure during restore.
**Regression**: either defer the release until every row of the frame has finished, or have `restore_binding` keep the camera refused (not restored over a foreign binding) when the rebind fails, plus a two-row case.

## Nitpicks

- **N1**. `select.rs:126` documents "the lower index on a tie" and the mutation `size > held` to `>=` stays green. A tie needs equal projected sizes across levels, for example a forward-facing axis that has already reached one voxel. A fixture would pin the documented rule.
- **N2**. `restore_binding` (`ray.rs:860`) releases every unbound texture on any refusal, including culled textures of a residency that fits the slots, so after a refused camera a fits volume re-uploads at the next pan. The plan's state table row at `.claude/plans/F-120-design.md:197` says "nothing released", while the ownership table at line 207 says the unbound ones are released, which is what the code does. One of the two rows should change.
- **N3**. The empty-selection fallback calls `volume.ready_bricks()` (`ray.rs:703`), which allocates a `Vec` on every camera request while the view is off the volume, for example during a pan drag. The plan scopes its no-allocation claim to the tick, so this is not a contradiction, but the first brick of a complete volume is `[0, 0, 0]` and needs no list.
- **N4**. AC8 says the start and end points of the four corner rays lie on the faces. `view_box_is_the_hull_of_the_rays` checks two corner starts and the centre start. AC13's "changes under zoom across a Q2 boundary" and AC14's "the ray still draws with culling" after a pyramid refusal have no browser assertion. The arithmetic behind each is covered natively.

## Verified clean

- **Brick region**. `brick_box` maps `[o - 0.5, o + e - 0.5]` through `level_centre` per axis, scales by level 0 spacing and places it along the matching `direction` column, the same basis as `Volume::voxel_world` (`ortho.rs:89`, `col(i) * spacing[i] * index[i]`), PS3.3 C.7.6.2.1.1. Checked by hand and by the AC5 and `c * spacing_k` mutation.
- **Separating-axis test**. Fifteen candidates, unnormalised cross axes are fine because both sides of the comparison scale together, the `1e-12` skip can only keep a brick, strict `>` keeps a touching brick (AC3 mutation red).
- **Projected voxel size and level rule**. `sqrt((a . right)^2 + (a . down)^2)` maximised over the three edges, `<=` against `millimetres_per_pixel`, NaN spacing refused before comparison. AC1, AC2 and the oblique AC2 expectations re-derived by hand, including `300 / 13 = 23.08` at k3.
- **`VolumeRayCamera::view_box`**. Checked against `fit`: the world step per pixel is `direction * right * mmpp`, the centre is `voxel_world(panned_index)`, the first ray starts at `-radius` and `camera.first.w` is the diameter, so `(w - 1) * mmpp / 2` and `diameter / 2` are right in exact arithmetic. D1 is about the shader's `f32`, not this formula.
- **`pyramid_shapes` refactor**. Same first level (1), same stop rule, same dims as the old loop. `pyramid_bytes` hand check `(66560 + 8448) * 2 = 150016` re-derived.
- **Worker readout**. `[65, 4, 3]` at `[1.6, 0.8, 10]` mm gives level 1 `[33, 2, 2]` at `[3.1515, 1.6, 15]`, 264 bytes, re-derived. Budget refusal is not stored and is retried, a generation refusal is stored. The residency's `bytes` grows by exactly `pyramid_bytes`, which equals the store growth that `Budgeted for Volume` reports. Only construct calls `place` in the worker, so a generated pyramid is never dropped under a held `Generated` state.
- **Reply layout**. `write_record` ends at byte 92, the readout occupies 92 to 108 in success and refusal, a duplicate viewport and a pre-fit refusal both write `no-view`. JS offsets and the state table match the Rust words.
- **Binding plan**. First binding 1, a complete held binding stays complete, an incomplete one keeps its prefix clamped to the new visible count, capacity is the visible count. `rebound` compares the recomputed held prefix with the candidate prefix, and release at commit only happens when the residency's texture count exceeds the slots.
- **Tier C**. `fit_ray_camera` refuses `TierCUnavailable` before the pyramid or readout, and the page shows no chip without ray facts.
- **Boundary**. No `as` cast added. One `#[expect(clippy::too_many_arguments)]` with a reason and two `cfg_attr(..., allow(dead_code))` for host builds, both justified at the site. `wasm-bindgen` stays in `ocelli-wasm`. No pixels cross the boundary.

## Limitations and handoff

- `volume-ray.mjs` was not run this pass. D2 is a code trace of the page and is not reproduced in a browser. S2 is plausible and not reproduced.
- Tier B was not exercised. The author records tier B browser evidence for AC11 and AC13 as unavailable because of a pre-existing `appearancePeerRollback` failure.
- Decision 3 says `docs/lld/volumes.md` states the margin coupling. No LLD file is in the staged diff, which is expected before `/complete-feature`, and remains owed there with the F-296 note that the margin arrives with the neighbouring-brick gradient.
- The F-296 input from the author session was taken into account: the absent one-cell margin is correct against the current shader and is not a finding. D1 is a separate `f32` tolerance and F-296's margin would hide it only incidentally.
- Next owner: the author remediates D1 to D3 and S1, S2, then a fresh independent pass reviews the changed material.
