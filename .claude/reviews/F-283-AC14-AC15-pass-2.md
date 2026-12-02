F-283 AC14 AC15 pass 2: 1 defects, 1 smells, 2 nitpicks.

Scope: `git diff HEAD^ HEAD`, commit ea0d266f, against the pass 1 report and the lead rulings after it at the end of .claude/plans/F-283-design.md.

Runs on this tree, with CARGO_TARGET_DIR=/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/target-f283d, all green:

- cargo test -p ocelli-folder-viewer
- vitest examples/folder-viewer, npm run lint, tsc --build --force
- view-tools.mjs and mpr.mjs on their own, bounded at 1500 s
- prose_check.py and the duplicate scan

I also ran a reviewer probe (scratch rev-f283d-p2/probe.mjs and probe3.mjs). It drives the MPR preset over a 48 by 32 by 20 CT volume on the axial, sagittal, coronal, oblique and acquired modes, at 0, 90, 180 and 270 degrees. At each turn it reads the readout at the drawn picture's corners against the hand-computed grid corner and the fixture value 10c + 20k.

## Pass 1 findings

- **D1 closed.** On the axial and acquired planes all four corners at every quarter turn name the hand-computed column and row. The axial values match 10c + 20k. On the sagittal and coronal planes, every point inside the cell names the right pixel at every turn. A turn clears a standing readout.
- **D2 closed.** The letters hide at 90, 180 and 270 on every mode and return at 0 with the facts reply's own letters.
- **D3 closed.** The preset's sagittal cell at still index 24 turns on the rotate wheel and steps 24 to 25 on the scroll wheel.
- **S1 closed for the stack crossing.** A stack view at Rotate 90 plus Flip horizontal enters the preset unturned on all three cells. Stack brings back rotate 90 with the flip, also after an axial-to-sagittal change in between. Re-entry from the turned stack also starts at 0. See S1 below for the turn between planes.
- **S2 closed.** With the refusal deleted, the request count moves from 0 to 1 and the row goes red.
- **S3 closed** for the AC14 and AC15 prefixes. See N2.
- **N1 closed.**
- **N2 half closed.** See N1 below.

## The requestValue change beyond the ruling

It is correct and needed. Before it, the MPR branch of `requestValue` never wrote `valueState.cell`, `column` or `row`. `volumeProbeReply` drops any reply whose cell and position do not match those fields, so F-203's pointer readout never printed a probe value under a real pointer. My pass 1 probe saw only the bare "C n  R m". The new block matches the stack branch's record:
- it resets when the cell changes
- it writes the column and row before the request
- it leaves `valueState.key` empty, so the stack branch resets on the way back

It also makes `leavePointerFor` work for an MPR cell, because `valueState.cell` now names it.

Worth knowing for later: mpr.mjs has no pointer-driven readout assertion, which is how the dead readout shipped with F-203. The new view-tools D1 row is now the only browser evidence for the MPR readout. Deleting the record turns its two value checks red.

## Defects

### D1. A quarter turn of a non-square plane pushes part of it out of the cell, and nothing in an MPR cell can bring it back

Where: page.html:15967. `volumeLayout` fits the canvas to the cell from the unturned grid box and then turns the wrap, so a turned plane is not refit.

The stack route fits a turned picture through `rotatedExtents` in `fitScale` (page.html:8082-8088), so its whole picture stays in the cell. MPR has no pan and no zoom, so the clipped part cannot be reached.

Measured in the preset's 3 by 1 layout:
- The sagittal cell is 366 px wide. At 90 and 270 degrees its turned plane is 809 px wide.
- Pointing at the cell's left and right edges reads rows 15 and 6 of 20. So rows 1 to 5 and 16 to 20, the plane's head and foot ends, are off screen.
- The coronal cell behaves the same, 763 px wide in a 367 px cell.
- At 180 degrees and on the near-square axial plane nothing is lost.

A reader who turns a sagittal or coronal plane a quarter turn loses up to half of it without being told.

Fix: in `volumeLayout`, take the fit from `rotatedExtents(gridWidth, gridHeight, vp.rotation)` as `fitScale` does, and size the unturned box from that fit. Add a browser row asserting that at 90 degrees the sagittal canvas's turned bounding box lies inside the cell box.

The worker then gets a resize message, and so a re-present, for each degree of a drag. The lead may prefer to refit only on a quarter turn and accept clipping at other angles. That is a ruling to write down either way.

## Smells

### S1. A turn carries across a plane change inside MPR, which the new README sentence does not say

Measured: the axial cell turned to 30 degrees, then Sagittal chosen in the Plane control, shows the sagittal plane at 30 degrees. `volumeSetMode` returns before `volumeEnterCell` for a cell already in an MPR mode (page.html:15567-15580), so the reset never runs.

The new sentences in README.md, more.html and use.html say "Entering an MPR mode starts the plane unturned". A reader can fairly take choosing Sagittal as entering a mode. A 30 degree turn picked for an axial plane has no meaning on a sagittal one. The letters hide and the readout is right, so nothing shown is wrong.

Fix: either reset `vp.rotation` to 0 on a plane change between MPR modes, or say in the three pages that a turn stays through the Plane control's plane changes. Add an assertion for the behaviour chosen.

## Nitpicks

### N1. Two refusals still name the plane in other words than the clearing

page.html:14556, the overlay grid refusal, and the lens refusal both still end "because the volume worker draws its plane.". The clearing and the slice intersection refusal end "because the volume worker draws the cell's plane.". The ruling asked for one wording. Fix: change those two refusals and the two exact-match checks in view-tools.mjs.

### N2. The AC14 pass line still prints beside a red AC14 rotate row, and one turn helper can hang the suite

view-tools.mjs:2402 suppresses the AC14 line only for findings prefixed "AC14:". The new rows for the rotate behaviour report under "D1:", "D2:", "D3:" and "S1:". Under my mutation batch A, the AC14 hold line printed above eight D1 and D3 failures.

Separately, `wheelTo` in `mprTurnRows` (view-tools.mjs:1614) loops with no bound. A mutation that stops the axial wheel turning would hang the suite until the outer timeout instead of naming the row.

Fix: include those prefixes in the AC14 filter, and cap `wheelTo` at 36 bursts with a named failure.

## Mutations

Each was applied to page.html, run through view-tools.mjs, and restored with `git checkout examples/folder-viewer/src/page.html`. The tree is clean.

- Dropping the inverse turn in `volumePoint` turned the D1 column and row checks red.
- Reverting the wheel gate to `currentImage` turned the three D3 checks red.
- Dropping the `requestValue` record, alone in batch B, turned both D1 probe-value checks red.
- Dropping the rotation term from the MPR letters predicate turned the D2 check red.
- Removing the entry reset turned the S1 entry check red.
- Deleting the slice intersection refusal turned the sentence, held and request-count checks red.
