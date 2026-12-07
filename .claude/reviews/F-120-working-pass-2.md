# F-120 review, pass 2

**Reviewed**: staged tree `190e06745a21f957728d97208e206fa02bcaa19d` against HEAD `39612994`, confirmed with `git write-tree` before the pass and after every mutation batch. The remediation is `git diff 37c00769f531125028542b21038a1eb7261f8b17 190e06745a21f957728d97208e206fa02bcaa19d`. HEAD moved by one F-296 intake commit that touches no F-120 file. Unstaged paths are not reviewed. None existed during the pass apart from the reviewer's temporary mutations, each restored.
**Author / reviewer**: author is another Claude session, which wrote the code and the remediation. Reviewer is an independent Claude subagent that wrote none of it and did not write pass 1. Both are the same model family, which is the independence limitation.
**Result**: 3 defects, 0 smells, 2 nitpicks

## Acceptance challenged

- **Decision 16, the f32 guard band (pass 1 D1)**. Emulated `raycast.wgsl` `camera_ray` in numpy `float32`, with and without FMA, and measured for every sampled cell the smallest widening that makes the cell meet the exact `f64` ray (`review-p2/f32walk.py`, independent of the selector). A deliberate 0.1 voxel offset in the start reads back as 0.069, so the metric responds. Across the AC10 volume, a `[512, 512, 300]` CT, a `[512, 512, 3000]` thin-slice body CT, `[512, 512, 2000]` at `0.2 x 0.2 x 1.0` mm, `[256, 256, 4000]` at `0.05 x 0.05 x 1.0` mm, and an axis of 8192 and of 16384 voxels (the residency texture's `max_texture_dimension_2d` bound) with rays walking the long axis, the worst error is 2.2e-4 voxel, about 1/280 of the 1/16 guard. The rustdoc's "128 f32 ULP at index 4096" is right: `ulp(4096) = 2^-11` and `(1/16) / 2^-11 = 128`. No realistic configuration exceeding the guard was found.
- **AC12 through the real caller (pass 1 D3)**. Mutated `restore_binding` to skip the rebind, rebuilt with `viewer-browser-prepare` and ran `volume-ray.mjs` on tier A. It times out at `volume-ray.mjs:1274`, the held-frame snapshot after the Ramp then Flat redraw. Restored, rebuilt, and the clean run exits 0.
- **Decision 17 through a lifecycle the tests do not cover**. A first entry's capacity retry interrupted by a mode change, followed by an unrelated 3D entry that fits. The real `volumeRayReply` reports a zoom the view is not at. See D1.
- **Decision 11 through a two-row consumer combination**. Two 3D cells on one residency, one opening on an oversized volume in the same frame as the other's pan. The first entry's refusal releases textures mid-frame through `volume_release_ray_row`. See D3.
- **README's "widest view the device can draw"** against the clean browser run's own receipt, which opened at zoom 2 with 38 bricks in view under 46 slots. See D2.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `bin/ocelli.sh test ocelli-volume` | staged tree | now | 0, `tests/select.rs` 14 passed including the four new fixtures |
| `bin/ocelli.sh test ocelli-render --test ray_selection -- --include-ignored --test-threads=1` | staged tree, real adapter on this Mac | now | 0, 2 passed, AC10 includes pan `[-117.24198, 0]` |
| `bin/ocelli.sh cargo test -p ocelli-wasm --features volume-worker --lib` | staged tree, host build | now | 0, 279 passed, 21 ignored |
| `bin/ocelli.sh clippy` on ocelli-volume, ocelli-render, ocelli-wasm | staged tree | now | 0 each |
| `npx vitest run` page-volume.test.ts and volume-worker.test.ts | staged tree | now | 0, 219 passed |
| Mutation `F32_GUARD_VOXELS = 0.0` | select.rs | now | select red (`axis_aligned_keys_and_touching_faces`), GPU red `culled frame differs at camera 0 0 [-117.24198, 0.0] 1` |
| Mutation remove the nine cross axes | select.rs | now | red, `an_edge_edge_gap_needs_a_cross_axis` only |
| Mutation remove the three view axes | select.rs | now | red, `an_oblique_view_face_alone_can_separate` only |
| Mutation remove the three brick axes | select.rs | now | red, `an_oblique_brick_face_alone_can_separate` only |
| Mutation tie `size > held` to `>=` | select.rs | now | red, `a_projected_size_tie_takes_the_lower_level` only |
| Box distance by alternating projection, `review-p2/boxes.py` | the three new SAT fixtures, guarded bricks | now | edge-edge 0 at d 0.2 and 0.63 mm at d 1.0, view face gap 0.300 mm, brick face gap 0.185 mm, neighbours touching, matching every fixture |
| f32 walk emulation, `review-p2/f32walk.py`, `stress.py`, `check2.py`, `check3.py` | configurations above | now | worst 2.2e-4 voxel, sanity offset measured |
| `viewer-browser-prepare` then `OCELLI_F255_TIER=A node .../volume-ray.mjs`, `restore_binding` rebind skipped | ray.rs mutated, then `git checkout` | now | 1, `TimeoutError` at `snapshot` from `rayCulling` `volume-ray.mjs:1274` |
| Same, clean | staged tree, rebuilt | now | 0, "Opened 64 bricks at zoom 2 with 38 in view under 46 slots, kept the view on a refused reset and a refused rebind" and "The 384-brick source exceeded 46 measured slots at zoom 8" |
| `node review-p2/stale-zoom.mjs` | real `volumeRayReply` and `volumeRayFit` extracted from page.html the way page-volume.test.ts does | now | false "3D opened at zoom 2" sentence for a zoom 1 entry, see D1 |

Every mutated file was confirmed clean with `git diff -- <file>` before the edit and after `git checkout -- <file>`.

## Defects

### D1, a dropped capacity retry leaves a stale zoom that the next 3D entry reports

**Where**: `examples/folder-viewer/src/page.html:22627` to `22629` and `22653` to `22656`, with `volumeLeaveCell` at `page.html:21849` and `volumeSetMode` at `page.html:21678`, neither of which clears `mprCapacityZoom`
**What**: a first-entry `ray-capacity` sets `vp.mprCapacityZoom` to the retry zoom. It is cleared only by the next reply that passes the guard on line 22627. If the user chooses Stack or another plane before the retry's reply, `volumeLeaveCell` or the sequence bump drops that reply at the guard, before the clear. The next 3D entry in that cell, on any series that draws at zoom 1, then shows "3D opened at zoom 2, because the whole volume needs more GPU bricks than this device can bind. Zoom out to see more, up to that limit."
**Why it is wrong**: a false status about the view's zoom and the volume's size. Decision 17 says the page "says which zoom it opened at".
**Evidence**: `review-p2/stale-zoom.mjs` runs the real `volumeRayReply`. After the refusal `mprCapacityZoom` is 2, after the dropped reply it is still 2, and the zoom 1 entry's reply produces the sentence above. Neither `volumeLeaveCell` nor `volumeSetMode` mentions the field.
**Scope and regression**: any cell that leaves 3D during the retry window, a few round trips long. Clear `mprCapacityZoom` where the cell leaves or re-enters 3D, or tie it to the generation and sequence it was armed for. A page unit case: refusal, mode change, fitted entry, no sentence.

### D2, README says a large volume opens at the widest view the device can draw

**Where**: `README.md:25` to `27`, the same phrase in the comment at `page.html:22621` to `22623`
**What**: the page tries zoom 2, 4 and 8 only. A volume that fits at zoom 1.2 opens at zoom 2, and the wheel can then zoom out to a wider view that still draws, which the page's own sentence invites ("Zoom out to see more, up to that limit"). README also leaves out that a volume that does not fit at zoom 8 is refused.
**Why it is wrong**: microscope section 3, a false sentence in README. `use.html` words it correctly ("at zoom 2, 4 or 8, whichever is the widest view the device can draw", meaning the first of the three that fits).
**Evidence**: the clean browser run on this Mac opened the culling fixture at zoom 2 with 38 bricks in view under 46 slots, so a wider view draws.
**Scope and regression**: prose only. Say "opens at zoom 2, 4 or 8, the first that fits, and is refused beyond zoom 8".

### D3, a refused first entry releases textures mid-frame, contradicting the S2 remediation's claims

**Where**: `crates/ocelli-wasm/src/volume/ray.rs:478` and `ray.rs:518` call `volume_release_ray_row`, which runs `release_unused_volume_ray_bricks` unconditionally at `crates/ocelli-wasm/src/canvas.rs:735`. The contradicted claims are the `restore_binding` rustdoc at `ray.rs:849` to `852`, the `release_above_slots` rustdoc at `ray.rs:831` to `838`, plan decision 11 at `.claude/plans/F-120-design.md:106`, and `docs/lld/render-graph.md:276` to `278` ("only when the volume holds more textures than `volume_ray_brick_slots`")
**What**: in `volume_draw_rays`, rows are prepared in order. Row A, a held 3D cell, stages a rebound candidate, so A's held textures outside the candidate are bound by no row. Row B, a second cell on the same residency opening 3D on a volume over the slots, is refused `ray-capacity` at zoom 1 by design (decision 17). `stage_prepared_ray` then calls `volume_release_ray_row(B)`, which drops every unbound texture of the residency, including A's held ones, during the frame. If A is then refused at presentation, `restore_binding` re-uploads them. A finish-phase refusal of a first entry (`ray.rs:518`) does the same between rows. Separately, a peer cell leaving 3D on a volume that fits releases the other cell's culled textures, so its next camera change uploads again.
**Why it is wrong**: the rustdoc says "Nothing is released during a frame, so every held texture still exists and the rebind uploads nothing". Decision 11 says "Nothing is released while a frame is still committing or refusing rows" and "A volume whose whole grid fits the slots never releases". The LLD says the worker releases "only when" above the slots. Each is false for this combination. No wrong pixel was found: `upload_brick` refusals are deterministic, so a brick that uploaded once re-uploads, and `restore_binding` still rebinds. The consequence is extra uploads and four false claims.
**Evidence**: code trace through the lines above. Not executed, because the host worker tests have no device and no browser case opens two 3D cells on one residency.
**Scope and regression**: two 3D cells sharing a residency. Either let `volume_release_ray_row` leave the release to the frame's sweep when called inside `volume_draw_rays`, or narrow the four sentences to what holds. A two-cell browser or worker case that counts `brickUploads` across a peer's refused first entry pins either choice.

## Smells

None.

## Nitpicks

- **N1**. The rewrite of `rayCulling` and `rayAdmission` dropped the browser assertions that a `ray-capacity` refusal carries `lod.state` `available` and that the status names "Level N is selected for this view". Only the page unit test covers that half of AC13 now.
- **N2**. Pass 1 N4 is partly open. AC8 now checks all four corner starts, but no end point. AC13's change across a Q2 boundary and AC14's pyramid refusal still have no browser assertion. The arithmetic behind each is covered natively.

## Pass 1 findings

| Pass 1 | Status | Evidence |
|--------|--------|----------|
| D1, f32 boundary | Closed | Guard `1/16` voxel, GPU AC10 with the pass 1 camera passes, guard 0 turns it red, emulated worst error 2.2e-4 voxel up to a 16384 axis |
| D2, no route to a zoomed first ray | Closed, with new D1 and D2 in the replacement | Retry at 2, 4, 8 drives the real flush, clean browser run opens at zoom 2 and refuses at zoom 8 for the 384-brick source. use.html and more.html match behaviour |
| D3, AC12 untested | Closed | Skipping the rebind times out at `volume-ray.mjs:1274`, clean run exits 0 |
| S1, separating axes only verified one way | Closed | Removing each axis group, and the tie mutation, turns exactly one new fixture red. Fixture geometry re-derived by box distance |
| S2, cross-row release before refusal | Partly closed | The frame sweep fixes the commit-then-refuse order. `volume_release_ray_row` still releases mid-frame, see D3 |
| N1, tie rule | Closed | `a_projected_size_tie_takes_the_lower_level`, red under `>=` |
| N2, restore releases | Closed | `restore_binding` no longer releases, plan state and ownership rows agree |
| N3, fallback allocates | Closed | Complete volume uses `[0, 0, 0]`, `ready_bricks` only for a partial one |
| N4, AC8, AC13, AC14 assertions | Partly closed | Four corner starts now checked, see N2 |

## Verified clean

- **Guard band placement**. Applied in level 0 index space after `level_centre`, on both ends of every axis, before scaling by level 0 spacing, so it is a sixteenth of a level 0 voxel on every brick face as the rustdoc and `docs/lld/volumes.md` say. AC3's quarter-voxel row still excludes, the new 1/32 row keeps.
- **Four new fixtures**. Hand geometry checked: `oblique_axes` is orthonormal, the guarded corner `63.5625`, the `0.315` mm reach and `0.185` mm gap, and the tie volume's 1 mm projected size at every level.
- **Frame sweep**. `touched` is collected before rows are consumed, covers every prepared row, and `release_unused_volume_ray_bricks` keeps any key any graph row binds, so a sweep after the last row cannot drop a binding. A duplicate-viewport row's bogus handle counts zero textures. `reshow_ray` sweeps after its own one-row frame, and recovery's `take_active_rays` clears every held ray first, so each reshow stages from nothing.
- **Failed staging**. An upload or bind refusal in `stage_ready_bricks` leaves the previous binding, because `bind_volume_ray` is the last step and refuses without replacing. New uploads stay unbound until the sweep, which releases them only above the slots, so they stay bounded.
- **Page retry**. Retries only when nothing in 3D is shown, sends through `mprPlaneDirty` and `volumeSchedule`, stops at zoom 8, and a held view's refusal restores its controls through `volumeRefusalRestore`. The held and first-entry sentences match the unit tests and the browser run.
- **use.html and more.html**. Every changed sentence checked against the page and the browser run.
- **LLD**. `volumes.md` selection section matches `select.rs`, `ray_camera.rs` and the worker, `level_centre` is the shared mapping, `cache.md` is accurate. `render-graph.md` is accurate except the "only when" in D3.

## Limitations and handoff

- Tier B was not run. The plan records its pre-existing `appearancePeerRollback` failure.
- D3 is a code trace and was not executed. No wrong pixel is claimed for it.
- The f32 analysis is an emulation of the WGSL arithmetic, not a GPU measurement beyond the AC10 cameras. A driver whose division is less accurate than correctly rounded IEEE would add error, and the margin is about 280 times the worst emulated case.
- Reviewer scratch is under `review-p2/` in the session scratchpad. After the pass `git write-tree` printed `190e06745a21f957728d97208e206fa02bcaa19d` and `git status --short` showed the staged entries only, plus this untracked review file.
- Next owner: the author remediates D1 to D3, then a fresh independent pass reviews the changed material.
