F-246 integration pass 1: 0 defects, 2 smells, 0 nitpicks.

Scope: the conflict resolutions in merge c6614351 and the coordinator's commit b542643c.

## The merge resolutions

Nothing from either side was lost. `git show --remerge-diff c6614351` shows:

- bin/ocelli.sh:70, the viewer-browser description names marks-history.mjs, interpolation.mjs and mpr.mjs, and the feature list ends F-284, F-203, F-246. bin/ocelli.sh:396 and :397 run interpolation.mjs with F246_VIEWER_BINARY and then mpr.mjs, so both arm lines are kept.
- page.html:9279, paintOverlays keeps F-246's `updateInterpControl(vp)` ahead of F-203's MPR corner block in full.
- page.html:10723, the lens placing branch is `vp.lensArmed && !mprCell(vp)` with F-246's Linear refusal inside it. The press branch above it already excludes an MPR cell, so the order is right and no refusal reaches an MPR cell.
- page.html:16013 to :16040, F-246's interpolation select listener and F-203's orientation select and two angle readers are both kept.
- view-tools.mjs:2610, F-246's live AC2 linear case replaces the old open-evidence trip wire. The trip wire's purpose was to turn red once a control existed and demand the live case, so dropping it is the intended outcome, not a loss.

## The coordinator's commit

Hiding is the right behaviour. F-246-design.md:354 says "No orthographic or volume interpolation is introduced", and F-203-design.md:1012 and :1106 refuse a linear raster as `SecondInterpolant` on the MPR path, so a selector on an MPR cell would offer a choice that acts on the hidden stack draw only. F-203's own rule for the per-frame tools is that the stack view's state returns on Stack, and the committed mode does.

Browser drive, release viewer, the mpr.mjs fixture, cell 0. Linear chosen and committed (select 1, committed 1, grey interpMode 1, control visible). Axial entered: control hidden, select 1, committed 1, no trial, zero chooseInterpolation calls, zero select change events and zero preview fetches. Coronal inside MPR: the same. Stack: control visible again with select 1, committed 1, grey interpMode 1, and the only fetch was `/histogram`. A Nearest choice made just before a Sagittal entry committed Nearest and returned with select 0 on Stack.

Checks: vitest 684 of 684, lint clean, tsc --build --force clean, prose_check clean, the duplicate scan clean, view-tools.mjs, mpr.mjs and interpolation.mjs each exit 0 under the 1500 second bound.

### S1. No browser row drives the hide through an MPR entry and back

examples/folder-viewer/src/page-volume.test.ts:354 calls `updateInterpControl` directly with `mprMode` set. It fails if the `!mprCell(vp)` guard at page.html:7415 goes, but it cannot fail if the hide is never reached on entry. volumeEnterCell sets `vp.mprMode` before `paintOverlays` at page.html:17500, and only that order hides the control. The MPR corner row now stubs `updateInterpControl` out, and neither mpr.mjs nor view-tools.mjs's AC14 row (view-tools.mjs:2644) reads `.interp`. Moving the `vp.mprMode = mode` assignment below `paintOverlays`, or dropping the call from paintOverlays, would leave the selector showing on the plane with every suite green.

Fix: extend the AC14 MPR row in view-tools.mjs, or an mpr.mjs row, to assert `.interp` is hidden after entry. Then assert it is visible after Stack with the select at the committed value. Also assert no preview request goes out between the two, the drive above in suite form.

### S2. The user docs do not say the selector hides in an MPR mode

examples/folder-viewer/src/use.html:743, examples/folder-viewer/src/more.html:157 and README.md:176 each say every viewport draws with its own mode from the selector under the image. README.md:524 to :528 and more.html:361 list what the per-frame tools do in an MPR mode and leave the selector out. A reader who chose Linear and then entered Axial sees the selector vanish, and no page explains it or says the mode comes back on Stack.

Fix: add one sentence to the MPR paragraph in README.md, Use and More's MPR section. It should say the interpolation selector hides in an MPR mode because the volume worker draws the plane, and that Stack shows it again with the cell's committed mode. Add the same exception to the three selector paragraphs.

## Housekeeping

The worktree root has a `target/` with `f216-runs` and `vendor-tests` in it. The concurrent gate rerun created it, because `bin/ocelli.sh:218` sets `CARGO_TARGET_DIR="$ROOT/target/vendor-tests"` itself. It is left in place because that gate is still running. Remove it once the gate finishes.
