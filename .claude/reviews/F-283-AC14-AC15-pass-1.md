F-283 AC14 AC15 pass 1: 3 defects, 3 smells, 2 nitpicks.

Scope: `git diff sprint/s49 HEAD`, commits 368e99d1 (AC14) and bbaf4501 (AC15), against the AC14 and AC15 rows in .claude/scratch/F-283-AC14-extract.md.

Runs, all on this tree with CARGO_TARGET_DIR=/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/target-f283d:

- cargo test -p ocelli-folder-viewer: green, 326 plus the smaller binaries.
- vitest examples/folder-viewer, npm run lint, tsc --build --force: green.
- view-tools.mjs and mpr.mjs on their own, bounded at 1500 s: both exit 0.
- prose_check.py: clean. Duplicate scan: no duplicate top-level declaration.
- A reviewer probe (scratch rev-f283d-p1/probe.mjs and probe2.mjs) on a 48 by 32 by 20 synthetic CT volume, driving the MPR preset, every MPR mode, the wheel, the drag, Stack and re-entry.

## Defects

### D1. The pointer readout on a rotated MPR plane names the wrong pixel, so the value and patient position are quietly wrong

examples/folder-viewer/src/page.html:15955 turns `.mpr-wrap` with `rotate(Ndeg)`, but the pointer still maps through `volumePoint` (page.html:16108) and `volumeProbePixel` (page.html:15373), which divide the pointer's offset by the canvas's `getBoundingClientRect()`. That box is the axis-aligned bound of the turned canvas, so the rotation is never inverted.

Scenario, measured: the MPR preset, the axial cell, Rotate planar chosen, the wheel turned 18 steps to 180 degrees. The pointer 3 px inside the drawn picture's top-left corner reads "C 1  R 1". The drawn pixel there is column 48, row 32, so the probe asks the worker for the opposite corner and prints that value and that patient point under the pointer. At 270 degrees the same corner still reads "C 1  R 1". The coronal cell behaves the same. With this fixture the value differs by 470 between the two corners, and on a real CT it is a different tissue. This is the "pixel that is quietly wrong" class, and the README sentence at README.md:489-490 ("the pointer readout names the value and patient position under the pointer from the worker's probe") stops being true the moment the plane is turned. A secondary symptom: a wheel or drag turn does not clear the standing readout, because `volumeLayout` calls `leavePointerFor` only when the box width changes (page.html:15944-15949), so the readout stays on the pre-turn pixel.

Fix: invert the cell's rotation before the grid mapping, with the same rotate step `clientToImage` already uses (page.html:10499-10508). Take the pointer offset from the cell centre, turn it by `-vp.rotation`, and map it through the canvas's unturned box (its `offsetLeft`, `offsetTop`, `offsetWidth`, `offsetHeight` inside the wrap, which fills the cell, page.html:465-468) rather than `getBoundingClientRect()`. Call `leavePointerFor(vp)` when the transform string changes, outside `pointerPlaces`, as the stack layout does. Add a browser row that turns the plane to 180 and to 90, reads the corner readout and asserts the hand-computed column and row, and confirm it goes red with the inverse removed.

### D2. The orientation letters stay on a turned MPR plane and name the wrong edges

page.html:8662, the MPR branch of `paintEdges`, hides the letters only for `!showLetters || !letters || vp.tileMode`. The stack branch (page.html:8670) also hides them for `turnedOrFlipped(vp)`, because the edge nodes do not turn with the picture.

Scenario, measured: the preset's axial cell at 180 degrees still shows "R L A P" on left, right, top and bottom, where the drawn edges are now L, R, P and A. The sagittal and coronal cells and the oblique and acquired modes keep their letters at every turn too. A reader who trusts the letter on the left edge is told the wrong side of the patient. The drag and wheel paths already call `paintEdges(vp)` after each turn, so only the predicate is missing.

Fix: add `|| vp.rotation % 360 !== 0` to the MPR hide predicate, the stack branch's rule. Assert in the AC14 row that every edge node is hidden at 330 degrees and shown again at 0.

### D3. On a sagittal cell whose still index is past the stack's image count, the wheel does nothing, so the new README sentence is false there

The wheel handler returns at page.html:9603, `if (!currentImage(vp)) return;`, before the rotate branch at page.html:9608. `currentImage` reads `series.images[vp.viewIndex]`, and in a named MPR plane `viewIndex` is the plane's still index along its own axis, not a stack position.

Scenario, measured: the preset over 20 slices of 48 columns puts the sagittal cell at index 24. `currentImage(viewports[1])` is null, so with Rotate planar chosen two wheel bursts leave the rotation at 0 (the drag on the same cell turns it to 315, so the tool itself works). README.md:491-492, added by this commit, says "while it is chosen the wheel turns the plane 10 degrees a step instead of moving it". On a real study this is common: a 512-column CT of 100 slices puts the sagittal and coronal planes at 256. The same gate also stops the scroll-tool wheel there (index 24 stays 24), which is F-203's sentence and predates this diff, but the fix is one line for both.

Fix: in `onWheel`, for an MPR cell gate on `vp.mprFacts` (or on the cell's residency) instead of `currentImage(vp)`. Extend the AC14 row to wheel the sagittal cell at its preset index.

## Smells

### S1. A stack rotation now carries into the MPR plane, while Rotate 90 refuses there and the flips do not carry

page.html:15955 reads `vp.rotation`, which is the cell's stack rotation as well. Measured: a stack cell turned to 90 with Rotate 90, then entering Axial, shows the plane turned 90. Pressing Rotate 90 in the MPR cell then refuses with "Rotate is not available in an MPR mode". The other way, a plane turned to 330 returns to Stack at 330. A held horizontal flip does not follow the cell in, so a stack view turned and flipped enters as turned only. Before this diff the plane ignored the rotation. None of this is in the README or the AC14 row, and with D1 and D2 open it makes a quietly turned plane reachable without the reader choosing Rotate planar in the mode.

Fix: decide it and write it down. Either reset the plane's turn on entry and keep the stack's turn for the return, or keep the carry and say in README.md and more.html that the cell's turn crosses the mode change while the flips do not, with a browser assertion for the chosen behaviour.

### S2. The "no request sent" half of the AC14 refusals cannot go red

examples/folder-viewer/tests/browser/view-tools.mjs:1452 opens one series and the preset fills all three cells with MPR planes, so every candidate source is excluded and the link route sends no request whatever the toggle does. Mutation run: deleting the MPR refusal from `setSliceInter` (page.html:14497) left the toggle held and the request count unchanged. The row went red only on the sentence and the held state, never on `requestsBefore` (view-tools.mjs:1489). The AC14 failure mode "a control that sends a link request from an MPR cell" is therefore not what the counter proves.

Fix: give the row a stack cell beside the MPR cell that is a real link source (a second series in the Frame of Reference, or the preset followed by Stack in one cell), so an accepted toggle would send a body, then confirm the counter goes red with the refusal removed.

### S3. The AC14 and AC15 summary lines claim a pass even when the rows are red

view-tools.mjs:2146 and view-tools.mjs:2151 print "the exclusion and the clearing hold" and "the view controls hold ... refusing by name with no request and no worker message sent" unconditionally. Under the mutation that disabled the AC15 clearing, the log printed the AC15 "hold" line and then three AC15 failures, and the AC14 "hold" line printed above five AC14 failures. The exit code is right, but a reader scanning the log for evidence reads a pass sentence beside a red row.

Fix: print those lines only when `problems(rows)` holds no AC14 or AC15 entry, or reword them as what was driven rather than what held.

## Nitpicks

### N1. README.md:490-493 indents the list continuation by 4 spaces where the item uses 3

The commit also re-indents the existing "pointer from the worker's probe" line from 3 to 4. It renders the same, but it is an unrelated whitespace change in a line the diff did not need to touch. Fix: keep 3.

### N2. Two wordings for one fact

The toggle refusal reads "Slice intersection is not available in an MPR mode, because the volume worker draws its plane." (page.html:14497) and the new clearing reads "The slice intersection is not available in an MPR mode, because the volume worker draws the cell's plane." (page.html:15614). Fix: one form for both, so the README quotes one sentence.

## What holds

- AC14 refusals: the lens, slice intersection and overlay grid each refuse by name on every MPR cell with no worker message, and Rotate 90 still refuses.
- AC14 rotate: the drag reaches 330 and the wrap carries `rotate(330deg)` on the axial, sagittal, coronal, oblique and acquired modes. The wheel steps 10 degrees on the axial and coronal cells and leaves the still index alone. The change adds no pixel arithmetic and no re-reslice, and no resize message is sent for a turn.
- AC15: entering through the preset with both toggles held clears both, unpresses both buttons and writes the both-form sentence. Re-entering through the Plane control with only slice intersection held writes the single form. After Stack the toggles start off and re-toggling names each MPR neighbour's exclusion in the notice.
- Mutations: removing the setTool exception for rotate-planar turned four AC14 checks red, forcing the wrap transform to "none" turned the stage check red, and disabling the AC15 clearing block turned three AC15 checks red. Each was restored with `git checkout examples/folder-viewer/src/page.html`, and the tree is clean.
- more.html's added sentences describe what the page does, apart from the readout claim D1 makes false under a turn.
