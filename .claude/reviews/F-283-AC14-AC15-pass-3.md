F-283 AC14 AC15 pass 3: 0 defects, 0 smells, 0 nitpicks.

Scope: `git diff HEAD^ HEAD`, commit bf13599f, and the AC14 and AC15 work as a whole in `git diff sprint/s49 HEAD`. Checked against the pass 2 report and "Lead rulings after the AC14 and AC15 review pass 2, 2026-11-29" at the end of .claude/plans/F-283-design.md.

Runs on this tree, with CARGO_TARGET_DIR=/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/target-f283d. All are green:

- cargo test -p ocelli-folder-viewer
- vitest examples/folder-viewer, 654 tests
- npm run lint, and tsc --build --force
- view-tools.mjs and mpr.mjs on their own, each bounded at 1500 s
- prose_check.py, and the duplicate scan with 1 inline script and no duplicate

No target/ is left at the worktree root, and the tree is clean.

## Pass 2 findings against the rulings

- **D1 closed.** `volumeLayout` (page.html:15975-15983) takes the fit from `rotatedExtents(gridWidth, gridHeight, vp.rotation)`. That is the helper `fitScale` already uses (page.html:8072-8089). The only new arithmetic is that call, with no new formula. At 0 and 180 degrees the helper returns the sizes unchanged, so the unturned fit is the same as before.
- **S1 closed.** `volumeSetMode` resets `vp.rotation` to 0 on a plane change inside an MPR mode and re-lays the cell (page.html:15576-15583). `mprStackRotation` is left untouched, so Stack still restores the stack's own turn.
- **N1 closed.** The lens refusal (page.html:11059) and the overlay grid refusal (page.html:14556) now end "because the volume worker draws the cell's plane.", the same as the clearing, slice intersection and rotate.
- **N2 closed.** The AC14 summary line is held back by any of the AC14, D1, D2, D3 or S1 prefixes (view-tools.mjs:2511).
- **N3 closed.** `wheelTo` (view-tools.mjs:1580) stops after 36 bursts and throws a named error. The longest climb a row asks for is 18 bursts.

## Reviewer probe in headless Chromium

The probe is in scratch rev-283-p3/probe.mjs. It uses the suite's own 48 by 32 by 20 CT fixture in the MPR preset's 3 by 1 layout. It turns each plane through 90, 180, 270 and 0 degrees. At each turn it checks the turned canvas box against the cell box and reads the readout 3 px inside each of the turned picture's four screen corners. The expected corner comes from inverse-rotating the screen offset.

- **Sagittal, cell 1, a 32 by 20 grid.** At 90 and 270 the canvas is 117 by 366 CSS px and its turned box is inside the 366 px wide cell. It measured 809 px wide in pass 2.
  - All 16 corner reads name the expected column and row.
  - The values match 10c + 20k at column 24: R 20 reads 240 (k 0) and R 1 reads 620 (k 19).
- **Coronal, cell 2, a 48 by 20 grid.** At 90 and 270 the canvas is 175 by 366 and its turned box is inside the cell.
  - All 16 corner reads are right, with values 0, 380, 470 and 850 at the four grid corners.
  - Back at 0, both planes return to their unturned fit (258 by 809 and 366 by 763). The backing extent equals the CSS box at every turn.
- **Plane changes.** The stack view was turned 90 before the preset. The axial cell was turned 30 and changed to Coronal, which gave rotation 0 and wrap "none". The coronal cell was turned 270 and changed to Oblique, which gave 0 and "none". Stack then gave rotation 90 and stage "rotate(90deg) scale(1, 1)".
- **Refusal wording.** The lens, slice intersection, overlay grid and Rotate 90 refusals on an MPR cell all end "because the volume worker draws the cell's plane."

## Mutations

Each was applied to page.html alone and restored with `git checkout examples/folder-viewer/src/page.html`.

- **Batch A** made three changes:
  - the fit reverted to the unturned `gridWidth` and `gridHeight`
  - `vp.rotation = 0` removed from `volumeSetMode`
  - the lens refusal reverted to "draws its plane."

  The new vitest row "fits a quarter-turned non-square plane through the turned extents" went red. In view-tools.mjs, both D1 fit rows went red (sagittal 809 px and coronal 763 px across 366 px cells). The S1 plane change row went red with rotation 30. The AC14 lens wording row went red. The AC14 summary line did not print.
- **Batch B** stopped the MPR wheel from changing `vp.rotation`. The suite stopped in 44 s with "wheelTo did not reach 90 degrees in 36 wheel bursts on cell 0, the wheel stopped turning the plane", and did not hang.

## Docs

The README, use.html and more.html sentences are true as measured:

- a plane change inside a mode starts unturned
- Stack restores the stack view's rotation
- the turn is fitted through the stack route's turned extents, so a quarter turn stays whole

## Outside scope, not a finding

`HISTOGRAM_MPR` (page.html:1281) ends "because the volume worker draws the plane.". It is F-203's text, not changed on this branch, and it is not one of the refusals the N1 ruling named.
