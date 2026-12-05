# F-283 slice C, review pass 1: 0 defects, 1 smell, 4 nitpicks, verdict not clean

Slice C ef241656 on 9ecf2679, worktree `ocelli-wt/f283b`. I reviewed
`git show HEAD`, 3 files, against `.claude/plans/F-283-design.md` rows AC10
and AC12 and lead ruling 2 ("Image Laterality and the isotropic fixture"),
and `.claude/plans/F-263-design.md` N3 and the round 3 lead amendment. I
read page.html by grep and bounded ranges only.

## Defects

None.

## Smells

| ID | Finding |
|----|---------|
| S1 | The ETDRS button help now contradicts the page. `"tool-etdrs"` (page.html 1304) still says the readout names "no nasal or temporal side while Image Laterality is not shown", and the section comment (page.html 9889-9893) still says the readout "refuses the nasal and temporal sides while Image Laterality is not in the shown attributes". Since this slice an image with (0020,0062) or (0020,0060) set to L or R gets the side named, which the suite's own green run shows ("outer temporal", "outer nasal"). The help is user-facing text, and the README paragraph this slice edited is now ahead of it. |

## Nitpicks

| ID | Finding |
|----|---------|
| N1 | Two texts name only Image Laterality although Laterality (0020,0060) also counts. The README line added here says "when the image's Image Laterality names one", and the no-side readout says "no nasal or temporal name without Image Laterality" (page.html 9960). Neither is false for the commonest case, but both understate the read-second rule this slice delivers. |
| N2 | The browser case does not pin the precedence. Its fixtures carry (0020,0062) alone or (0020,0060) alone, so swapping the order in `laterality_of` leaves the suite green (mutation below). The disagreeing pair is pinned in Rust by `inspect_reports_the_image_laterality` (tests/preview.rs 2284-2310, L in 0062 with R in 0060 reads L, and a blank 0062 falls through to 0060), and that test goes red. The page reads one field and owns no precedence, so AC10 is met by the Rust test plus the browser plumbing, and a browser disagreeing case would only re-prove the field transport. I do not count it as missing. |
| N3 | The detector refusal mutation goes red through a 30 s `waitForFunction` timeout in `etdrsRefusal` (marks-tools.mjs 666), not through its named row "the detector case placed a grid". The wait expects the status text to change, and a placed grid changes nothing. The run still exits 1 with a stack trace naming `etdrsRefusal`, but the placement evidence lines are not printed on that path. |
| N4 | The new case states "outer temporal for L, outer nasal for R" (marks-tools.mjs 744-746) without naming the face-on fundus convention the F-263 lead amendment asks the test to cite. The citation exists in `packages/core/src/marks.test.ts` 142, so the convention is cited in a test, only not in this one. |

## Mutations

Each was applied alone with a scratch script, run, and restored with
`git checkout`. Browser runs were `node examples/folder-viewer/tests/browser/marks-tools.mjs`
on a rebuilt release viewer.

| Mutation | Result |
|----------|--------|
| Precedence swapped in `laterality_of` (preview.rs 4194), (0020,0060) read first | Rust red: `inspect_reports_the_image_laterality` "inspect did not give \"laterality\":\"L\"" on the both-present case, reading R. Browser green (N2). |
| Row-sign flip dropped, `etdrsRegion(dxMm, dyMm, ...)` (page.html 9956) | Red, exit 1, its own row: "the l readout outerSuperior read \"C 33  R 20  outer inferior ...\", not \"outer superior\"". |
| Detector accepted, `&& source !== "detector"` added to the placement guard (page.html 9903) | Red, exit 1, through a timeout in `etdrsRefusal` (N3). |

## Verified clean

- **Geometry, recomputed by hand.** `packages/core/src/marks.ts` 40-43 gives 32 steps and radii 0.5, 1.5 and 3 mm, the 1, 3 and 6 mm diameters. At 0.5 mm per px that is 0.5 / 0.5 = 1, 1.5 / 0.5 = 3 and 3 / 0.5 = 6 px. The spokes run from `innerPx` = 1 to `outerPx` = 6 at 45, 135, 225 and 315 degrees, so the ends are 1 · cos 45° = 0.70711 and 6 · cos 45° = 4.24264 on both axes with signs (+,+), (-,+), (-,-), (+,-) in row-down image space, which is the suite's table. The marks are 7, the circles 33 points closing on their start at centre + r along x. The 1e-9 bound against `Math.SQRT1_2` is sound.
- **Readouts, recomputed.** Centre (32, 24). (32.8, 24): 0.8 px = 0.4 mm < 0.5, central. (32, 20): dy = -4 px = -2.0 mm, flipped to +2.0, radius 2.0 in [1.5, 3), |dy| ≥ |dx|, outer superior, and unflipped it reads outer inferior. (46, 24): 14 px = 7 mm ≥ 3, outside. (36, 24): 2.0 mm with |dy| < |dx|, positive x. Each margin is at least 0.1 mm, so the sub-pixel client round trip the log shows (C 36 and R 20 where 1-based counting of 36 and 20 would give 37 and 21) moves no answer.
- **Nasal and temporal.** PS3.3 C.7.6.1 Image Laterality (0020,0062) takes R, L, U or B. C.7.3.1 Laterality (0020,0060) takes R or L and applies when Image Laterality is absent. `laterality_of` reads (0020,0062) first, treats an empty or all-space value as absent, then reads (0020,0060). The page names a side only for "L" or "R", so U, B, an unknown value and neither tag all keep the refusal. `temporalIsPositiveX = grid.laterality !== "R"` gives temporal at +x for L and at -x for R, the face-on convention, and the unnamed case masks the side word. The green run reads outer temporal for L, outer nasal for R, and the refusal with neither.
- **Refusals.** Imager Pixel Spacing alone (PS3.3 C.7.6.16) without a magnification factor resolves to source `detector` (use.html 857, `ocelli-geom` calibration), which the guard refuses with `ETDRS_UNCALIBRATED`. Pixel Spacing "0.5\0.7" refuses with `ETDRS_ANISOTROPIC`. In both cases the suite checks the words and that no grid note was added.
- **The page change** adds no arithmetic. `etdrsLaterality(vp)` reads `displayedImage(vp).info.laterality`, the inspect field slice A1 added (preview.rs 4149), and parses no tag. Its one caller passes `vp` (page.html 9916).
- **The fixture** is synthetic, written under `os.tmpdir()` and removed in `finally`, never under `corpus/` or in git. The DS and CS values are padded to even length with a space and the UIs with a NUL.
- **AC13 and AC14 evidence unchanged.** `view-tools.mjs` is not in the diff, and its two "AC14 open evidence" lines (1673, 1861) stand. The spline delete chord block in marks-tools.mjs (401-430) is outside every hunk, and the README's "a chord observed on macOS only" is unchanged.
- **Duplicate top-level declaration scan:** `dupscan.mjs` from the canonical checkout, no duplicates, exit 0.
- **Runs**, with `CARGO_TARGET_DIR=ocelli-wt/target-f283b-rev`, on the restored tree:
  - `cargo test -p ocelli-folder-viewer`: 643 passed, 0 failed.
  - `cargo clippy -p ocelli-folder-viewer --all-targets -- -D warnings`: clean.
  - `cargo fmt --all --check`: 0.
  - `npm run lint`: 0. `npm run typecheck`: 0.
  - `npx vitest run examples/folder-viewer`: 598 passed, 9 files.
  - `node examples/folder-viewer/tests/browser/marks-tools.mjs` alone: exit 0.
  - `bin/ocelli.sh gate viewer-browser`, under my own 40 minute alarm: ALL GREEN, exit 0, the placement lines printed.
  - `bin/ocelli.sh gate docs`: ALL GREEN.
  - `python3 scripts/prose_check.py`: OK, 2115 files.
  - The gate run left `target/` at the worktree root, and I removed it. git status is as found apart from this report.

F-283 slice C, pass 1: 0 defects, 1 smell, 4 nitpicks.

Verdict: not clean. S1 is stale user-facing help that contradicts the side naming this slice delivers. The geometry, the side rule, the precedence and both refusals are right, and the row-sign and precedence mutations go red.
