# F-283 slice B, review pass 1: 5 defects, 4 smells, 4 nitpicks, verdict not clean

Slice B 24bb9f0b on 20e5d5a0, worktree `ocelli-wt/f283b`. I reviewed
`git show HEAD`, 8 files, against `.claude/plans/F-283-design.md` scope
items 1 and 2, AC1, AC2 and AC16, Approach steps 1, 2 and 4, the Tests and
User-facing documentation sections and the three Lead rulings sections. I
also checked the plan sections the extract left out, the state transitions
table, the compatibility paragraph and AC14. I read page.html by grep and
bounded ranges only. F-203 slice D's page at `ocelli-wt/f203c` was read, not
changed.

## Defects

| ID | Finding | Evidence |
|----|---------|----------|
| D1 | The lens shows the previous grey after a frame, window or invert change. The plan says the disc re-renders when the frame or window changes. | `applyGrey` calls `drawGrey` (page.html 6631), whose new `renderLens` call (7536) runs before `adoptGrey` assigns `vp.grey = grey` (6660). So the stamp still carries the old grey's serial and returns at the stamp check. Then `layoutViewport` returns at 7924 on the unchanged layout stamp, which is "fit" in fit mode, before its `renderLens` at 8085. Probe, added to `lensFixture` and then reverted: after clicking Invert, the main canvas texel (76, 48) reads 0 but the lens pixel at +24 still reads 255, with the grey serial still 1 in the stamp. After a second Invert the lens reads 0 while the picture is back to 255. So the disc is always one reply behind, which is a pixel that is quietly wrong. Separately, the stamp's window width term reads `vp.shownWindow.widthText`. `shownWindow` has `width` (6661), not `widthText`, so that term is always empty. |
| D2 | An armed lens takes every later primary press in its cell, not just the placing click. | `placeLens` leaves `vp.lensArmed` true, so any primary press outside the disc goes through the armed branch again (page.html 9265-9270). It re-places the lens and returns before the tool dispatch. While a lens is placed, the length tool, a primary W/L, pan or rotate drag and every drawing tool get no primary press in that cell. The plan says "the next primary click inside that viewport's picture places one lens" and "That click is consumed". The suite asserts the re-placing as correct (`lensFixture`'s `replaced` row), so it locks the behaviour in. The armed branch also places on a press outside the picture, because `clientToImage` returns a point for any client position. |
| D3 | The lens's pixel mapping exists twice, and the copy that draws has no fixture that could fail. | `renderLens` builds its own `setTransform` from rotation, flips, scale, aspect, factor and ratio (page.html 10418-10440). `lensSamplePoint` (10328) is the function the vitest fixtures pin, and the page never calls it. In the browser, the 30-degree row reads grey 255 at texel (74, 43). That texel is ring by d² = 125, and the wrong mappings also land on ring: no rotation gives (76, 48) with d² = 144, the reversed sign gives (74, 52) with d² = 116, and no aspect correction gives (74, 42) with d² = 136 (synthetic.rs `sample_hu`, ring band 36 to 144). Mutation: I reversed the rotation in `renderLens`'s `setTransform` and view-tools.mjs exited 0. The plan's AC2 lists "the rotation and pixel aspect uncorrected in the sampling" as an implementation the test must reject. |
| D4 | The pin the plan requires over `NAV`'s length and the new button ids and sentences is missing. | Plan Compatibility ("adds one pin over `NAV`'s length and the new button ids in the same change that adds the buttons") and the Tests table's Pin row, which the extract carries. `NAV` grows in this commit (page.html 1229). grep over `examples/folder-viewer/tests/*.rs` finds no `NAV`, `tool-rotate-planar` or `toggle-lens`. |
| D5 | Two observations named in the AC rows are not asserted. | AC2, and lead ruling 1: "asserted in the browser case drawing the rotated copy at a 30-degree rotation" for the plain magnifier's general branch. No suite drives `#toggle-mag` under a 30-degree rotation. AC1: "a drag to -90 followed by re-entering one-to-one ... draws the same pixels as a direct 270". The row reads only mode, rotation and `oneBacking`. |

## Smells

| ID | Finding | Evidence |
|----|---------|----------|
| S1 | The AC16 tile refusal check passes on the wrong sentence. | The hide sentence before it, "The placed lens is hidden in tile mode, ...", also contains "tile mode". With the `setLensArmed` tile refusal removed, `refused` read the hide sentence and passed. The run went red only through the unrelated "did not place again" row. |
| S2 | The "+26 the edge column 77" row cannot test the floor tie. | The canvas samples destination pixel centres, so the device pixel at +52 samples page x 77.125, not 77.0, and any tie rule gives column 77. The +25 row does catch a half-pixel shift (76.625). The plan's "page x 77.0 exactly" boundary is proven only on the unused `lensSamplePoint`. |
| S3 | The lens's open evidence is unrecorded or mislabelled. | The linear-unavailable sentence has no trigger on this branch. The F-246 More row reads "No mode selector" and page.html has no interpolation control, so leaving it out is right. But nothing records it as open evidence the way AC15 is recorded. The lens MPR check is printed as "AC15 open evidence", and the lens MPR row is AC14. |
| S4 | The More placement does not match where a reader would look. | The planar rotate and lens paragraph sits in more.html's "Reference line and reference cursor" section (308). The "One to one" section (550-562) does not name the new rotation refusal. The paragraph also states an MPR refusal that no reader can reach on this tree. |

## Nitpicks

| ID | Finding |
|----|---------|
| N1 | page.html 7896 still says "The drop shows no reason". The rotation exit now writes one, and the plan's state table asks for this comment to change. |
| N2 | The tile entry sentence says "The placed lens is hidden", but the code removes the lens (`vp.lens = null`, 5873), so leaving tile mode does not bring it back. |
| N3 | The remote refusal reads "The rotate-planar tool is not available on the remote frame.", the internal id in a user sentence. This is the existing pattern at 5242. |
| N4 | `lens-move` snaps the lens centre to the pointer and does not keep the press offset, so a press off centre jumps the disc. |

## Mutations

Each was applied alone to page.html and restored with `git checkout`.

| Mutation | Result |
|----------|--------|
| The drag's `drag.originRotation - sweep` changed to `+ sweep` | Red. view-tools.mjs exit 1: "AC1: the drag left rotation 30, not 330 within half a degree", the stage matrix row, and the 270 and re-entry rows. |
| `placeLens` radius 125 changed to 100 | Red. exit 1: "AC2: the placing click left {...radius:100...}". Only the state row catches it. No pixel row depends on the radius. |
| The `setLensArmed` tile refusal line removed | Red, for the wrong reason (S1). exit 1 only through "AC16: the lens did not place again outside tile mode". |
| The `setTileMode` lens hide guarded off | Red. exit 1: "AC16: entering tile mode left lens {...}" and the second-entry row. |
| The rotation in `renderLens`'s `setTransform` reversed | Green, exit 0 (D3). |

## Verified clean

- **AC1 arithmetic.** About (300, 200), atan2(0, 173) = 0 and atan2(-100,
  173) = -30.0294 degrees. The code's `originAngle - now` is +30.0294, a
  counter-clockwise sweep on the y-down canvas. round(0 - 30.0294) = -30
  normalises to 330, and the suite reads `matrix(0.866025, -0.5, 0.5,
  0.866025, 0, 0)`. Rotate 90 writes `+90`, which is CSS `rotate()`,
  clockwise on screen. So the drag writing 330 for a counter-clockwise pointer
  sweep is the same convention, with the image following the pointer. The
  rotation is absolute: drag-start rotation and angle are read once in
  `onPointerDown`, so nothing accumulates. Crossing the atan2 branch cut is
  absorbed by the mod 360. The letters hide, the length label is unchanged,
  the wheel adds 10 per notch with scroll down and does not scroll, and one
  to one refuses at 350, exits at 330 and re-enters at 0 and 270.
- **AC2 lens arithmetic.** I checked the `setTransform` coefficients
  against `imageToClient` and they match (the forward map about the lens
  centre, scaled by factor and ratio once). At scale 1, factor 2 and ratio 2,
  device pixel +48 samples page x 76.125, column 76. That texel is ring
  (d² = 144), so 255 under window 40/400 `LINEAR`, because 700 HU is above
  239. +50 samples 76.625, column 76, 255. +52 to +104 sample 77.125 to
  90.125, the lung, -800 HU, 0. Vertical +68 samples row 60.23, ring, 255.
  Without the aspect correction it would land on row 65, body, 40 HU, about
  128. So the vertical row does discriminate. The lens samples nearest only,
  through `imageSmoothingEnabled = false` and an offscreen canvas painted
  from `vp.grey` by `paintGrey`. That matches the plan's Approach step 2,
  which names `imageSmoothingEnabled = false`. Invert is applied server side
  (`X-Ocelli-Invert`), so no window or LUT is re-implemented.
- **AC16.** Arming in tile mode refuses by name, and a placed lens is
  cleared with a sentence on tile entry, twice. The behaviour is right, but
  see S1 and N2.
- **The `mprCell` predicate.** Slice B did not add it. It already exists at
  HEAD~1 page.html 13801, from slice A2. Slice B calls it in
  `setLensArmed` and `renderLens`. f203c carries the same predicate (13946)
  reading `vp.mprMode`, which F-203 sets to a mode string or null (f203c
  2113, 14662, 14679, 14700). So the predicate does not collide with F-203's
  state, and only the comment "The mode is not on this branch" needs to go
  at merge. Calling the lens refusal open evidence is right under the plan's
  AC14 dependency note. Still open at integration: F-203's mode entry does
  not write the lens hide sentence. `renderLens` would hide the disc silently
  on the next layout.
- **Registration.** view-tools.mjs is already in the `viewer-browser`
  description (bin/ocelli.sh 70) and the arm (337). The planar rotate and
  lens paragraphs carry no story ID. The More row's delivery column follows
  the file's own pattern.
- **Duplicate top-level declaration scan.** I ran the parse-based
  `dupscan.mjs` from the canonical checkout. It printed no duplicates
  (exit 0).
- **Runs**, with `CARGO_TARGET_DIR=ocelli-wt/target-f283b-rev`, on the
  restored tree:
  - `cargo test -p ocelli-folder-viewer`: 634 passed, 0 failed.
  - `cargo test -p ocelli-viewport`: 111 passed, 0 failed.
  - `cargo clippy -p ocelli-folder-viewer --all-targets -- -D warnings`:
    clean.
  - `cargo fmt --all --check`: 0.
  - `npm run lint`: 0. `npm run typecheck`: 0.
  - `npx vitest run examples/folder-viewer`: 586 passed, 9 files.
  - `view-tools.mjs`: exit 0.
  - `bin/ocelli.sh gate viewer-browser`: ALL GREEN, exit 0.
  - `python3 scripts/guard_census.py`: OK, 1769 refusals in 105 files,
    all claimed.
  - `bin/ocelli.sh gate guards`: ALL GREEN.
  - `bin/ocelli.sh gate docs`: ALL GREEN.
  - `python3 scripts/prose_check.py`: OK, 2106 files.
  - git status is as found apart from this report.

F-283 slice B, pass 1: 5 defects, 4 smells, 4 nitpicks.

Verdict: not clean. D1 is a quietly wrong lens pixel after every frame or window change, D2 blocks the active tool while a lens is placed, D3 leaves the drawing mapping without a fixture that fails, and D4 and D5 are plan-required tests that were not written.
