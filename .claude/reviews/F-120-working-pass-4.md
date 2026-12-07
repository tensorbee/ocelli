# F-120 review, pass 4

**Reviewed**: staged tree `fc27da4ae0de520c23637638d2d9db2a00f992fb` against HEAD `39612994`, confirmed with `git write-tree` before the pass, after every mutation and at the end. The pass 3 remediation is `git diff 40810285d1e315932716cdeebff3e46e7fbcbb41 fc27da4ae0de520c23637638d2d9db2a00f992fb` (seven files), reviewed in depth, and the whole staged F-120 diff was read again for what passes 1 to 3 did not examine. Unstaged paths are not reviewed. None existed during the pass apart from the reviewer's temporary mutations, each restored.
**Author / reviewer**: author is another Claude session, which wrote the code and all three remediations. Reviewer is an independent Claude subagent that wrote none of it and did not write passes 1 to 3. Both are the same model family, which is the independence limitation.
**Result**: 3 defects, 0 smells, 3 nitpicks

## Acceptance challenged

- **Pass 3 D1 fix through every route that drops a ray row or reshows a ray.** Listed every caller of `settle_ray_bricks`, `volume_drop_ray_row_in_frame`, `volume_release_ray_row` and `release_unused_volume_ray_bricks`. The frame route in `volume_draw_rays` settles every touched residency after the last row, including a row whose `prepare_ray` refused, so a refused first entry there leaves nothing behind. The recovery route `reshow_ray` does not: a refusal inside `prepare_ray` returns through `?` before its settle. See D1.
- **Can "no row binds any texture of the volume" be true while a row is about to reuse them in the same frame.** No. The sweep runs after the last row of `volume_draw_rays` and after `reshow_ray`'s single row. Only ray rows read `bricks` (`graph.rs:4379` and `4489`, both inside `bind_volume_ray`), `bound` is a global scan over every graph slot's ray keys, and decision 13 keeps every held binding non-empty. A held 3D cell that sends no request this frame still binds its keys, so its residency counts as bound. A later frame's need is an upload, not a wrong pixel. Recovery reshows cells one at a time, so a refused present on the first of two cells sharing a residency releases textures the second reshow then uploads again, which is churn and not a defect.
- **The settle rule both ways, by mutation.** Dropping the "no row binds" half turns the GPU `ray_selection` test red at line 502 (`left: 0, right: 9`). Dropping the "above the slots" half, rebuilt with `viewer-browser-prepare`, turns `volume-ray.mjs` red at line 1252, "returning re-uploaded bricks released above the slot count" with `brickUploads` 64 unchanged. Both halves are guarded.
- **Every release, bound and memory claim in the plan, the rustdocs and `docs/lld/render-graph.md`.** Two rows on one residency is a supported layout (`residency.holds`). With two 3D cells zoomed on disjoint regions, each binds up to the slots, `settle_volume_ray_bricks` releases only unbound textures, so the residency holds up to twice the slots after the frame. See D3. The new rustdoc of `settle_volume_ray_bricks` begins with the old summary of `release_unused_volume_ray_bricks`. See D2.
- **Reply layout and the recovery reply path.** `RAY_RECORD_BYTES` 108 matches `REPLY_BYTES` and `LOD_AT` 92 in `ray.rs:28` to `30`. `rayReplies` and `recoveredRayReplies` are both `CAPACITY * RAY_RECORD_BYTES`, the device-loss probe at `volume-worker.js:1995` strides by 108, and `recoverRays` replies from whichever buffer the retry filled with the same stride. `RAY_LOD_STATES` order matches `LodReadout::words` (0 available, 1 descriptors, 2 refused, 3 budget, 4 view). A row refused before fitting writes `View` because `prepare_ray` resets `ray_lod` first.
- **Pyramid descriptor capture in `construct`.** The loop walks `volume.order` by sorted position, so descriptors are pushed in spatial order, one per slice, before any branch that could skip a slice. One unreadable padding range drops all descriptors and reports `pyramid-descriptors`, which is the plan's choice. The grouping already refuses a Modality LUT Sequence, so `modality_lut` is the series' own.
- **Page chip lifecycle.** The chip reads only `vp.mprRayFacts` while the mode is `ray`. Every route that clears or replaces the facts (`page.html:20917`, `21857`, `22842`, `22929`, `23304`, and the snapshot restores at `20764` and `20778`) reaches `syncVolumeBar`, and a non-ray mode hides it. A held view's refusal keeps the held facts, so the chip names the drawn view's level. During a capacity retry the facts are null and the chip is hidden.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `git write-tree` | index | now, start and end | `fc27da4ae0de520c23637638d2d9db2a00f992fb` |
| `bin/ocelli.sh test ocelli-volume` | staged tree | now | 0, `tests/select.rs` 14 passed |
| `bin/ocelli.sh test ocelli-render --test ray_selection -- --include-ignored --test-threads=1` | staged tree, real adapter on this Mac (the test returns an error, not a pass, without one) | now | 0, 2 passed including `culled_binding_draws_the_same_frame_as_the_full_binding` with the three settle cases |
| `bin/ocelli.sh cargo test -p ocelli-wasm --features volume-worker --lib` | staged tree, host build | now | 0, 279 passed, 21 ignored |
| `bin/ocelli.sh clippy` on ocelli-volume, ocelli-render, ocelli-wasm | staged tree | now | 0 each |
| `npx vitest run` page-volume.test.ts and volume-worker.test.ts | staged tree | now | 0, 220 passed |
| Mutation `held > slots \|\| !bound` to `held > slots`, GPU test | graph.rs, restored | now | 101, `ray_selection.rs:502` `left: 0 right: 9` |
| Mutation `held > slots \|\| !bound` to `!bound`, `viewer-browser-prepare` then `OCELLI_F255_TIER=A node .../volume-ray.mjs` | graph.rs, restored | now | 1, `volume-ray.mjs:1252` "returning re-uploaded bricks released above the slot count", `brickUploads` 64 |
| Same, clean | staged tree, rebuilt after the restore | now | 0. "Opened 64 bricks at zoom 2 with 38 in view under 46 slots, kept the view on a refused reset and a refused rebind, and released unbound bricks above the slot count" and "The 384-brick source exceeded 46 measured slots at zoom 8" |
| Code trace of the release routes | `ray.rs:110` to `184`, `430` to `523`, `564` to `585`, `763` to `850`, `canvas.rs:714` to `757`, `2011`, `volume.rs:2702`, `8190`, `8199`, `8743`, `8891`, `graph.rs:2140` to `2176` | now | D1, D2, D3 |
| Diff scan for ` as ` casts, `#[allow` and `unsafe` in added Rust | staged diff | now | none |

Every mutated file was confirmed clean with `git diff -- <file>` before the edit and after `git checkout -- <file>`.

## Defects

### D1, a recovery reshow refused during staging skips the settle and orphans its uploads

**Where**: `crates/ocelli-wasm/src/volume/ray.rs:570` (`let candidate = self.prepare_ray(handle, viewport, request, false)?;`), with the settle at `ray.rs:584` and the recovery caller at `crates/ocelli-wasm/src/volume.rs:8891`
**What**: recovery calls `take_active_rays` (`volume.rs:8743`), which takes every cell's `ray`, so each `reshow_ray` is a first entry. `stage_prepared_ray` opens a row, `stage_ray` uploads at least one brick in `stage_ready_bricks`, and any later refusal (a partial upload, `bind_volume_ray`, `volume_move_surface_to`, `set_volume_ray_camera`, `set_ray_appearance` or `graph.dirty`) drops the row through `volume_drop_ray_row_in_frame`, which releases nothing. `prepare_ray` then returns `Err`, the `?` at line 570 leaves `reshow_ray`, and `settle_ray_bricks` at line 584 never runs. The uploaded textures stay under `VolumeId(residency.id)` with no row binding them. They go only when a later ray frame touches that residency, or at the next device loss. If the series is released first, residency removal frees no graph brick (pass 3 trace, `volume.rs:2743`), so they stay for the session. This is pass 3 D1's orphan through the one route the remediation did not cover.
**Why it is wrong**: plan decision 11 (`.claude/plans/F-120-design.md:106`) says the settle runs "after a reshow during recovery", and the `settle_ray_bricks` rustdoc (`ray.rs:831` to `838`) says "a first entry dropped in the frame leaves no texture behind". HLD section 8 assumes GPU residency is either accounted or released.
**Evidence**: code trace through the lines above. Not executed. No export reports `volume_brick_textures`, and no case refuses a recovery reshow after its upload.
**Scope and regression**: recovery after a device loss, any 3D cell whose reshow is refused after its first upload. Rare, reachable, present on the staged tree only. Fix by settling on every exit of `reshow_ray`, for example computing the result of `prepare_ray` without `?` and settling before returning. The resize route (`volume.rs:8190` and `8199`) reaches the same early return with a held ray, where the row stays bound and the next settle cleans up, so it is not affected. The smallest regression is a worker case that refuses a reshow after upload and checks the residency's texture count, or a rustdoc and plan sentence narrowed to what holds.

### D2, `settle_volume_ray_bricks` carries the summary of another function and `release_unused_volume_ray_bricks` lost its rustdoc

**Where**: `crates/ocelli-render/src/graph.rs:2140` to `2164`
**What**: the new function was inserted between the doc comment of `release_unused_volume_ray_bricks` and its signature. The rustdoc of `settle_volume_ray_bricks` now begins "Release a retired source's unbound bricks, including an upload whose candidate binding refused. Other rows keep their ready keys. F-120. Settle ...", and its first sentence, the rustdoc summary line, says it releases unbound bricks, which it does not do for a bound volume within the slots. `release_unused_volume_ray_bricks` is now the only undocumented `pub fn` among the 99 in `graph.rs`.
**Why it is wrong**: microscope section 3, a false sentence in a public rustdoc, and the summary a reader sees in the crate index.
**Evidence**: `git show :crates/ocelli-render/src/graph.rs | sed -n 2135,2165p`, and an awk scan for a `pub fn` not preceded by `///` or `#[` that prints only line 2164.
**Scope and regression**: prose only. Move the two lines back above `release_unused_volume_ray_bricks`.

### D3, decision 11 and the settle rustdoc overstate the memory bound and the first-entry release

**Where**: `.claude/plans/F-120-design.md:106` ("GPU brick memory is bounded by the slot count while a row binds the residency" and "its textures go at the frame's settle"), `F-120-design.md:295` (Q1, "GPU memory is bounded by the slot count"), `crates/ocelli-wasm/src/volume/ray.rs:831` to `838` ("a first entry dropped in the frame leaves no texture behind")
**What**: `settle_volume_ray_bricks` releases only textures no row binds. Two 3D cells on one residency, each zoomed on a different region, bind up to the slots each, so the residency holds up to twice the slots after the settle, and up to `CAPACITY` times with more cells. The bound is the larger of the slot count and the union the rows bind. Separately, a first entry refused in a frame while another row binds the same residency within the slots keeps its uploads as that residency's culled textures, which is correct and bounded, but contradicts "its textures go at the frame's settle" and "leaves no texture behind".
**Why it is wrong**: microscope section 3. The plan is what `/complete-feature` writes the LLD from, and Q1 records the operator's answer in these terms. `docs/lld/render-graph.md:276` to `281` states the mechanism and is accurate.
**Evidence**: code trace of `graph.rs:2149` to `2162` and `ray.rs:180`. The layout is the two-cell layout pass 2 D3 used.
**Scope and regression**: prose only. Say the residency holds at most the larger of the slot count and the bricks its rows bind, and that a refused first entry's uploads go at the settle unless another row binds the residency within the slots.

## Smells

None.

## Nitpicks

- **N1**. Carried from pass 3 N1, still a nitpick. The three `mprCapacityZoom = 0` clears are unobserved, and the zoom-equality guard alone prevents the false sentence. No route was found where the clears change an outcome.
- **N2**. Carried from pass 3 N2, still a nitpick. AC8's end point takes the ray length from the hull under test. A longer uniform ray leaves the enclosing sphere and samples nothing, so culling cannot be wrong through it.
- **N3**. Carried from pass 3 N3, still a nitpick, with one note. The AC14 row names a browser case as its observation, and none exists. `the_ray_readout_names_a_refused_pyramid` covers the readout, and the refusal cannot affect culling because `level_readout` writes only `ray_lod` and the third key buffer, never the staged keys. The completion record should say AC14's browser half is unexercised rather than claim it.

## Pass 3 findings

| Pass 3 | Status | Evidence |
|--------|--------|----------|
| D1, refused first entry orphans its uploads | Closed for the frame route, open for the recovery route, see new D1 | Frame settle covers every touched residency including refused prepares. GPU mutation of the "no row binds" half red at `ray_selection.rs:502`. `reshow_ray` skips the settle on a staging refusal |
| D2, plan says `finish_ray` releases | Closed, with new D3 | Consumer row, ownership row, step 3 and Q1 now name the settle after the frame. Two bound and release sentences remain false for two rows, see D3 |
| N1, untested capacity zoom clears | Open, nitpick | No outcome depends on them |
| N2, AC8 end point from the hull | Open, nitpick | Harmless for culling |
| N3, AC14 browser case | Open, nitpick | Native and worker coverage only |

## Verified clean

- **`settle_volume_ray_bricks`**. `held` and `slots` read before the release, `usize::try_from` with a saturating fallback, `bound` scans every slot's ray keys, the release keeps any key any row binds, and the return is `held - after`. The three GPU settle cases match the rule and the GPU and browser mutations above show each half is guarded.
- **Frame ordering**. `touched` is collected before rows are consumed, every refusal inside `volume_draw_rays` uses `volume_drop_ray_row_in_frame`, `restore_binding` releases nothing, and the settle runs after the last row. `with_volume_graph` resolves the plane row of a viewport whose ray row was dropped.
- **Release routes outside a frame**. Leaving 3D, cell release (`volume.rs:2702`), the series rebinds at `3399`, `3833` and `4427`, and canvas re-attach (`canvas.rs:2011`) each remove the row and release every unbound texture. Eviction only removes residencies no cell holds. Device loss clears the graph's bricks.
- **`volume-worker.js`**. `readRayLod` reads four `u32` at 92, an unknown state maps to `no-view`, success and refusal replies both carry `lod`, the vitest cases cover both and the 108-byte stride of a two-record batch.
- **Page**. `volumeRayLodText`, `volumeRayLodChip` and the two `ray-capacity` sentences match the browser run's chip and status text. Tier C shows no chip because no ray facts exist.
- **User-facing documents**. README, `use.html` and `more.html` sentences on culling, the zoom 2, 4 and 8 retry, the held-view refusal, the level chip and level 0 still drawn match the page and the clean run. `docs/lld/volumes.md` and `cache.md` match the code.
- **Arithmetic**. No `as` cast, `#[allow]` or `unsafe` added. `select.rs` unchanged since pass 3.

## Limitations and handoff

- D1 and D3 are code traces and were not executed. The worker exposes no texture count, and no case refuses a recovery reshow after upload or opens two 3D cells on one residency.
- Tier B was not run. The plan records its pre-existing `appearancePeerRollback` failure.
- The browser evidence is tier A on this Mac only. The `ray_selection` GPU test ran on this Mac's adapter.
- Reviewer scratch is under `review-p4/` in the session scratchpad. After the pass `git write-tree` printed `fc27da4ae0de520c23637638d2d9db2a00f992fb` and `git status --short` showed the staged entries only, plus this untracked review file. The browser assets were rebuilt from the clean tree after the mutation run.
- Next owner: the author remediates D1 to D3, then a fresh independent pass reviews the changed material.
