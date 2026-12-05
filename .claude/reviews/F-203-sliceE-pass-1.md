F-203 slice E, pass 1: 4 defects, 4 smells, 2 nitpicks.

Verdict: not clean.

Reviewed HEAD f8aad660 in `ocelli-wt/f203e` against Approach steps 8 to 10, LLD impact and User-facing documentation impact in `.claude/plans/F-203-design.md`, through `.claude/scratch/F-203-sliceE-extract.md`. The slice touches six files: `tools/bench/subjects.json`, `docs/lld/benchmarks.md`, `docs/lld/cache.md`, `docs/lld/feature-availability.md`, `docs/lld/viewport.md` and `examples/folder-viewer/src/more.html`. Code claims were checked against this branch and against f203c's HEAD. f203c's HEAD is 8a17aa5b, the parent of this slice, so the two trees agree on every page, worker and Rust file. f203c was read and not changed. This is a review only and nothing was fixed. One probe touched the tree: an empty `tools/bench/src/runners/viewer_mpr_first_plane.mjs` was created, `scripts/bench_check.py` was run, and the file was removed. `git status` shows only this file beside the untracked `.venv`, `node_modules` and `tools/bench/node_modules` that were already there. The `target/f216-runs` directory that `cargo test -p ocelli-folder-viewer` wrote at the worktree root was removed.

## Requirement 1, the two subjects against step 8

| Step 8 field | `viewer.mpr_first_plane` | `viewer.mpr_plane_step` |
|---|---|---|
| Workload, the series the other viewer subjects use | the 1,693-file series of `viewer.open`, as asked, and unmeasurable, D1 | same, D1 |
| Start event | the construct post, false against the code, D2 | the plane post, true |
| End event | "the matching facts reply", which construct does not have, D2 | the matching facts reply, true |
| Clock | `performance.now()` in the page, the `wasm.cold_start` pattern | same |
| Release build | release wasm module, HLD 15.2 | same |
| No threshold | stated | stated |
| `unit` ms | yes | yes |
| `dimensions` host, profile, series | yes, and S1 | yes, and S1 |
| `tiers` A, B, C | yes | yes |
| `subject_story` F-203, `feeds` F-203 | yes | yes |
| Sample validity | a sample count only, S2 | a sample count only, S2 |

**The runner rule.** `scripts/bench_check.py:26-38` reads:

> The gate refuses these mechanically:
> 1. a runner file for a subject whose story is pending, archived or superseded, because a runner for a subject that does not exist can only be timing a stub,
> 2. an entry in `ci/bench-baseline.json` for a subject in one of those three statuses, because that is where an invented number would come to rest, and
> 3. a missing runner on a done story, and on a row that names no story. A done story requires the permanent instrument. A row that names no story exists today and must have one.
>
> An in-progress story may carry its real runner and measured baseline so that independent review can inspect the implemented subject before the story is marked done. Pending, archived and superseded stories remain unavailable.

`MEASURABLE_STATUS` (`bench_check.py:84-90`) sets `in-progress` to true. The refusal is `bench_check.py:236-244`, and the done-without-runner refusal is `bench_check.py:245-250`. `tools/bench/run.mjs:292-306` refuses the same runner at run time. The probe confirmed it: with an empty runner file in place the gate printed "viewer.mpr_first_plane has a runner at tools/bench/src/runners/viewer_mpr_first_plane.mjs and its subject story F-203 is 'pending' rather than in-progress or done".

The judgement is D3. Step 8's "with their runners" can be met before F-203 completes. The gate bars runners only because `docs/sprints/BACKLOG.md:432` still says `pending`, and `.claude/commands/start-feature.md:27-28` sets an implemented story's row to `in-progress`. At completion the rule turns around: a `done` F-203 with no runner fails `bench_check.py:245-250`, so F-203 cannot complete until both runners exist.

## Defects

**D1. Neither subject's workload can produce a figure.**
- Both rows name "the 1,693 synthetic 512 by 512 16-bit files of viewer.open in one series". That is what step 8 asks for, so the defect starts in the plan.
- **No geometry.** `mono16Part10`'s writer (`tools/bench/src/viewer_work.mjs:243-271`) writes no Image Position (Patient), no Image Orientation (Patient), no Pixel Spacing and no Frame of Reference UID. `frame_plane` (`crates/ocelli-volume/src/frames.rs:47-61`) refuses an empty Frame of Reference UID as `MissingFrameOfReference` and needs all three geometry values. No slice of that series can become a volume plane.
- **Over the residency budget.** If geometry were added, 1,693 × 512 × 512 × 2 is 887,619,584 bytes. `VOLUME_RESIDENCY_BYTES` is 268,435,456 (`crates/ocelli-wasm/src/volume.rs:98`), and `group_planes` (`crates/ocelli-volume/src/lib.rs:264-275`) refuses `ResidencyExceeded` before any decode runs. At 512 by 512 16-bit, the budget holds at most 512 slices.
- So `viewer.mpr_first_plane` always ends in a refusal status, and `viewer.mpr_plane_step` never reaches its first plane.
- `docs/lld/benchmarks.md`'s new paragraph repeats the workload.
- **Fix, routed to the lead as a plan amendment to step 8.** The workload must be a geometry-bearing series whose assembled size is within the worker's residency budget, and the row must name the generator that writes it.

**D2. `viewer.mpr_first_plane`'s start and end events are false against the code.**
- **The load happens earlier.** The definition says the construct post puts "the lazy module load ... inside the measured span".
  - The page spawns the worker at the first MPR mode (`page.html:16065-16081`).
  - It posts the canvas bind `stage` first (`page.html:15690-15694`), and `runStage` calls `ensureInstance()` (`volume-worker.js:745`). That is where the glue import and the instantiate happen (`volume-worker.js:369-393`).
  - Only after the bind reply does the page read and post every slice as `bytes` (`page.html:15740-15782`). Only after the last `bytes` reply does `volumeConstructCell` post `construct` (`page.html:15800-15803`).
  - So the module load, the worker's own top-level imports (`volume-worker.js:272-278`) and all the staging all fall before the start event.
- **Construct has no facts reply.** `runConstruct` answers a `status` (`volume-worker.js:810-815`, whose doc says "The reply is a status"). Only `runPlane` posts `facts` (`volume-worker.js:888`).
  - The first facts reply answers the first `plane` post, which `volumeFlush` sends on a later animation frame after the construct reply (`page.html:15825-15828`, `15456-15462`).
  - "The matching facts reply" of a construct post does not exist.
- The new `docs/lld/benchmarks.md` paragraph states both claims. They also contradict `docs/lld/viewport.md`'s new sentence, "The worker's module loads lazily at the first MPR mode", which is the true one.
- The wording comes from step 8.
- **Fix, routed to the lead as a plan amendment.**
  - Choose the start event that actually contains the lazy load, the MPR mode entry or the worker spawn, or else drop the claim that the load is inside the span.
  - End at the page's consumption of the facts reply to the first `plane` post after a successful construct.

**D3. Step 8's runners are absent, and F-203 cannot complete without them.**
- The implementer read the gate correctly for a `pending` row. But F-203 has been under implementation since slice A while `docs/sprints/BACKLOG.md:432` and `docs/sprints/CURRENT_SPRINT.md:10` still say `pending`. `start-feature.md:27-28` asks for `in-progress`, which the gate measures.
- `bench_check.py:245-250` refuses a done story with no runner, so `/complete-feature` for F-203 is blocked until both runners land.
- **What must happen, a lead decision on the ledger, which this slice rightly did not touch.**
  - Mark F-203 `in-progress` through `scripts/sprint_workflow.py mark-feature`.
  - Then land `tools/bench/src/runners/viewer_mpr_first_plane.mjs` and `viewer_mpr_plane_step.mjs` against the amended definitions of D1 and D2, before completion.
  - Measure them in the end-of-sprint batch.
- AC20's "before any runner exists" is satisfied today. It does not excuse the runners at completion.

**D4. `docs/lld/volumes.md` is not current, so "left untouched as already current" does not hold.**
- Slice C (1870e5bf, 2026-11-26) added the public `ObliquePlane::pixel_world` (`crates/ocelli-volume/src/ortho.rs:618-630`). Its doc calls it "the one home of the equation", the patient point the worker's probe reads (`crates/ocelli-wasm/src/volume.rs:2184`).
- No LLD names it (`grep -rn pixel_world docs/lld` is empty). `volumes.md`'s Last updated is 2026-11-24, which predates it.
- The rest of the file's F-203 content is present: F-203 in the F-IDs line, `frame_plane`, `group_planes`, `Volume::assemble_planes`, `named_plane`, `oblique_plane`, `ResidencyExceeded` and the generic `prepare` (`volumes.md:262-310`). The lines the plan said to rewrite no longer carry "adds no shader" or "no second upload".
- **Fix.** Add one current-state sentence for `pixel_world` under "Named planes" or the oblique section, and bump Last updated.

## Smells

**S1. Neither row can report its figure per tier.**
- Both rows declare tiers A, B and C, and step 8 gives the reason: "the plane answer now differs per tier". The dimensions are host, profile and series, as step 8 lists.
- `$fields.dimensions` defines the field as "What a figure has to be broken down by before it means anything". Every other A, B and C row carries `tier`: `render.first_frame`, `interaction.window_level_drag` and `interaction.scroll`.
- A tier A figure and a tier C figure would land in the same cell.
- Routed to the lead with D1 and D2: add `tier` to both rows' dimensions.

**S2. The sample validity is a count, not a rule.**
- `design.md:292-293` asks for sample validity. The rows give "the median of 5 fresh pages", and for the step row "the median of the step samples over 5 fresh pages" with no step count per page.
- Neither row says what invalidates a sample:
  - a refusal, which comes back as a `status` with `ok: false` rather than `facts` (`volume-worker.js:874-881`)
  - a reply the page discards for a left generation or a stale residency (`page.html:15918-15921`)
  - a tier other than the one recorded
- For the step row, `volumeSchedule` coalesces every index change in one animation frame into one `plane` post (`page.html:15456-15462`). A "step" can therefore be several index changes unless the runner forbids it.
- `viewer.scroll_rate`'s "Fewer than 120 keys is not a measurement" is the shape this row needs.

**S3. A ledger status is written into prose beside the ledger.**
- Three places say F-203 "is pending in docs/sprints/BACKLOG.md while this row is written" or "while this file is written": `docs/lld/benchmarks.md:708-711` and both `subjects.json` notes.
- The sentence goes false when F-203 goes in-progress, which D3 needs. CLAUDE.md corrects this shape twice: a value in prose beside the file that holds it.
- `subjects.json`'s `$about` already names `node tools/bench/run.mjs --list` as the source of each row's blocking status. "While this file is written" is also a history frame in an LLD that should state current state.

**S4. Two new sentences claim oblique MPR in the showcase, and on both HEADs it stops at 0 and 0 degrees.**
- f203c's pass 5 D2: the `.mpr-angle` labels keep `hidden` (`page.html:1032-1033`), so neither angle input can be shown.
- These claims depend on that queued fix:
  - `docs/lld/feature-availability.md`'s new paragraph. "F-203's orthographic and oblique MPR in the showcase declares ... Available", and tier C "with the same named-plane and oblique answers the F-X004 contract declares" as a showcase claim. The library half is true.
  - `more.html:166`, "per-cell plane modes on Images", under the row "Orthographic and oblique MPR". The Oblique mode is selectable, but its angle cannot be changed.
  - Not new in this slice but false until the same fix: `more.html:359` and `README.md:482`, "where Oblique shows two angle inputs".
- The new `viewport.md`, `cache.md` and `benchmarks.md` sentences do not depend on it.
- The smell closes when f203c's D2 fix lands with its angle row.

## Nitpicks

**N1. `more.html:166` and `:357` call the remote route "not available yet".** The plan's User-facing documentation impact and AC21 ask for it to be named as phase 2, which `feature-availability.md` does.

**N2. AC21 says "the More row and the LLD stating that an MPR series is held twice on the local route".** The More page states it in the MPR section (`more.html:360`) and not in row 166. Either is defensible, but the row was the line this slice edited.

## The other claims, checked true

- **`cache.md`.**
  - 256 MiB is `VOLUME_RESIDENCY_BYTES` (`volume.rs:98`), held outside the `Lru` and outside `GET /held`.
  - The double hold on the local route is as stated.
  - `ResidencyExceeded` comes before any decode (`lib.rs:264-275`).
  - Eviction is only of residencies no other viewport holds, least recently used first, and the refusal leaves the table untouched when even all candidates free too little (`evict_for`, `volume.rs:1358-1410`).
- **`feature-availability.md`.**
  - `show_ortho` is the GPU arm (`volume.rs:4050`, `4115`), with the mask in the same upload.
  - On wasm32 the fresh adapter must match on facts, full limits and full features (`probe.rs:751-770`, per f203c pass 5).
  - There is one resolve per worker, the stored adapter (`canvas.rs:1101-1150`).
  - Tier C is `present_cpu_plane` (`volume.rs:2606`).
  - Sheared and tilted stacks are refused as `ShearedVolume` (`volume.rs:226`, `297`, test `volume.rs:5220`).
  - A remote frame refuses MPR by name (`page.html:15339`).
- **`viewport.md`.**
  - The worker owns each cell's canvas, with `show_ortho` on A and B and `present_cpu_plane` into the cell's slot on C.
  - The module loads lazily at the first MPR mode, and the tier resolves once with `resolvedTier`'s stored adapter. The first-draw plane camera is watched by f203c's S3 row.
  - The paragraph is current state and sits in the orthographic planes section before "## Thick slab".
- **`benchmarks.md`.** The placement beside the folder viewer list is as the LLD impact asks. The false sentences are D1, D2 and S3.

## Requirements 3 and 4

- **The four touched LLD files.** Each adds F-203 to its F-IDs line and bumps Last updated to 2026-11-28. Each new paragraph is current-state prose with no history appended, apart from the pending sentence in S3.
- **`docs/lld/volumes.md`.** It is untouched, and it is not fully current, see D4.
- **No ledger, page, worker or Rust file changed.** `git diff --stat 8a17aa5b HEAD` lists only the six files above, and `subjects.json` is the bench registry rather than a ledger.

## Commands

Cargo ran with `CARGO_TARGET_DIR=/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/target-f203e-rev`, except `gate docs`, which ran with `…/target-f203e-rev-docs`. That directory was removed afterwards. Node ran under `env -u NODE_OPTIONS`, because the preload module NODE_OPTIONS names does not exist.

| Command | Result |
|---|---|
| `npm test` in `tools/bench` | 453 tests, 447 pass, 6 skipped, 0 fail |
| `python3 scripts/bench_check.py` | OK, 22 subjects, 10 baseline entries across 3 host classes |
| `python3 -m unittest scripts/tests/test_bench_check.py` | 27 pass |
| `node tools/bench/run.mjs --list` | both MPR rows listed as F-203 (pending) |
| empty `viewer_mpr_first_plane.mjs` runner, then `bench_check.py` | refused by the pending rule, the file removed |
| `npm run lint` | exit 0 |
| `npx tsc --build --force` | exit 0 |
| `bin/ocelli.sh gate docs` | ALL GREEN |
| `python3 scripts/guard_census.py` | exit 0, 1797 refusals all claimed, 0 watched by nothing |
| `python3 scripts/prose_check.py` | clean over 2133 files |
| `cargo test -p ocelli-folder-viewer` | 646 pass, 0 fail |
