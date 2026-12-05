# F-283 slice B, review pass 2: 1 defect, 3 smells, 2 nitpicks, verdict not clean

Fix round 1 6b2c7814 on 24bb9f0b, worktree `ocelli-wt/f283b`. I reviewed
`git show HEAD`, 7 files, against `.claude/reviews/F-283-sliceB-pass-1.md`
and `.claude/plans/F-283-design.md` scope items 1 and 2, AC1, AC2, AC14 and
AC16, Approach steps 1, 2 and 4, the state transitions table, the Tests and
User-facing documentation sections and the three Lead rulings sections. I
read page.html by grep and bounded ranges only.

## Defects

| ID | Finding | Evidence |
|----|---------|----------|
| D1 | The one-shot disarm breaks "pressing the button again removes the lens". After the placing click the button reads `aria-pressed="false"` while the lens is on screen. One press then re-arms the button and keeps the lens. Only a second press removes it. | `placeLens` sets `vp.lensArmed = false` (page.html 10499). The button handler is `setLensArmed(!(vp.lensArmed))` (4463), so the next press calls `setLensArmed(true)`, and that call removes nothing (10518-10522). syncToolButtons derives the pressed state from `vp.lensArmed` alone (5275). Probe, added to `lensFixture` after `placed` and then reverted: one press on the placed lens gave `{"lens":{"x":64,"y":48,"radius":125,"factor":2},"armed":true,"pressed":"true"}`. The plan says otherwise in scope item 2, the state table row for `#toggle-lens`, AC2 and Approach step 2. So do the More paragraph this commit rewrote ("disarms the button ... Pressing the button again removes the lens", more.html 552) and the button's help ("Press again to remove it", page.html 1309). The suite's `removed` row passes only because the earlier outside-picture step left the button armed. `outsideRow` then asserts the re-arm with the lens kept as correct (view-tools.mjs 1162-1179, 1606-1612), so the suite locks the behaviour in. |

## Smells

| ID | Finding | Evidence |
|----|---------|----------|
| S1 | The hand computation for the no-rotation wrong mapping is wrong in both places that state it. The row still goes red, but for a different byte than the comment says. | CSS (-12.75, -23.75) at factor 2 is (-6.375, -11.875). With no rotation: x = 64 - 6.375 = 57.625 and y = 48 - 11.875 / 1.4 = 39.518. That is cell (57, 39), dx -7 and dy -9, d² = 130. It sits inside the 36 to 144 ring band, so 700 HU, grey 255 under 40/400 `LINEAR` (PS3.3 C.11.2.1.2.1, 700 > 239). It is not (57, 36) in the body at 128. (57, 36) is the point with both the rotation and the aspect correction removed. Mutation: `lensSamplePoint` given `{ ...vp, rotation: 0 }` read 255 at the lung row. Comments at page-view-tools.test.ts 152-154 and view-tools.mjs 1035-1037. The other three cells hold (see Verified). |
| S2 | The one-shot disarm mutation turns the suite red only through a crash, so its own row never reports. | With `vp.lensArmed = false` removed from `placeLens`, view-tools.mjs exited 1 with `TypeError: Cannot read properties of null (reading 'x')` at 1182. The length drag re-placed the lens. The `#toggle-lens` click then disarmed and removed it, and `imageToClient(vp, null)` returned null. `problems()` never ran, so "the placing click left the button aria-pressed true, not disarmed" was not printed. |
| S3 | AC14 is still not recorded as open evidence in the run. | The only AC14 text is the failure-path label (view-tools.mjs 1627). A green run prints no AC14 line. AC2 linear prints one at 1777 and AC15 at 1795. The plan's AC14 dependency note and its Dependencies section say "recorded as open evidence, never a pass". AC14 also covers planar rotate on the MPR cell's plane and the toggle refusals there, and the run names neither as open. The row cannot record a pass, which is right. It records nothing. |

## Nitpicks

| ID | Finding |
|----|---------|
| N1 | The N4 press-offset fix has no row that fails without it. The lens drag presses at the disc centre (`lensAt` is the centre, view-tools.mjs 1181-1186), so the offset is 0. Setting `lensOffsetX` and `lensOffsetY` back to 0 would leave `dragged` at 94. I found this by inspection, not by a run. |
| N2 | The linear trip wire only matches a `<select>` whose id or aria-label contains "interpolation" (view-tools.mjs 1771-1774). If F-246 lands a control of another shape, the row stays open and silent and does not turn red. It still never passes, which is what the plan requires. |

## Mutations

Each was applied alone to page.html with a scratch script and restored with `git checkout`. Each was run through `node examples/folder-viewer/tests/browser/view-tools.mjs`.

| Mutation | Result |
|----------|--------|
| Lens rotation sign: `lensSamplePoint` maps through `{ ...vp, rotation: -vp.rotation }` | Red, exit 1, one row: "the 30-degree lung texel (52, 42) reads 255, not grey 0". The ring row at (74, 43) still reads 255, as pass 1 predicted. |
| Lens rotation removed: `{ ...vp, rotation: 0 }` | Red, exit 1, the same lung row reading 255 (S1: not 128) |
| Inverse sign in `renderLens`'s derived matrix (`b`, `c` positive) | Red, exit 1, the lung row reading 255. The drawing now depends on the derivation the fixtures pin. |
| Aspect correction removed: `{ ...vp, aspectY: vp.aspectX }` | Red, exit 1: the lung row reads 128 and the vertical row (64, 60) reads 128, not 255 |
| One-shot disarm removed from `placeLens` | Red, exit 1, by TypeError at 1182, not by its own row (S2) |
| D1 render order: `renderLens` back between `drawGrey` and `adoptGrey`, the later call removed | Red, exit 1, one row: "D1: after the invert the lens texel reads 255 against the picture's 0" |
| Direct-270 independence: the drag stores -90 in place of 270 | Red, exit 1: the 270 rows and "does not draw the same pixels as a direct 270". The direct 270 is driven by assignment through Fit and re-entry, not compared against itself. |

## Verified clean

- **D1 closed.** `renderLens` runs in `applyGrey` after `adoptGrey` writes `vp.grey` (6632-6639). `drawGrey` has the one caller at 6631, and the tile path's `adoptGrey` (7666) is in tile mode, where the lens is removed. The stamp's window width term now reads `shownWindow.width`, the `widthText` copy (6669). The invert row reads 0 against 0.
- **D2 closed in its own terms.** The placing press must land inside the picture extent (9277), and the length drag after placement draws its mark. The fix brought in the new D1 above.
- **D3 closed.** `renderLens` derives its transform from three `lensSamplePoint` reads. I checked the inverse: (1/det)[[py.y, -py.x], [-px.y, px.x]] times the ratio gives `a`, `c`, `b` and `d` as written, and the translation maps `centre0` to the backing centre. That is exact for an affine map.
- **Lens 30-degree read at CSS (-12.75, -23.75), recomputed.** The device read (half - 26, half - 48) has its centre at -25.5 and -47.5 device pixels, which is that CSS offset at ratio 2. At factor 2, R(-30) gives rx = -11.4584 and ry = -7.0966. So the point is (52.5416, 48 - 7.0966 / 1.4 = 42.9310), cell (52, 42). The body ellipse holds it. Ring d² is 180, so not the ring. The left lung ellipse gives 36·144 + 36·64 = 7488 ≤ 9216. That is -800 HU, grey 0. Reversed sign: (64.4167, 38.3775), cell (64, 38), d² = 100, ring, 255, as claimed. No aspect correction: (52.5416, 40.9034), cell (52, 40), d² = 208, and the lung test gives 9280 > 9216, so body, 40 HU. 40 HU gives ((40 - 39.5) / 399 + 0.5) · 255 = 127.8, so 128, as claimed. No rotation: 255, not 128 (S1).
- **Plain magnifier 30-degree read, recomputed.** Ratio 1, `mag` 160 wide, so the read (60, 60) has its centre at offset (-19.5, -19.5). R(-30) gives (-26.637, -7.137). Divided by power 2 times shownX 1 and shownY 1.4, that is (-13.319, -2.549), so the canvas point is (50.681, 45.451), cell (50, 45). Ring d² is 205, so not the ring. The left lung gives 16·144 + 9·64 = 2880, so grey 0. No rotation: (54.25, 41.04), cell (54, 41), d² = 149, and the lung test gives 12352 > 9216, so body, 128. Reversed sign: (60.43, 38.49), cell (60, 38), d² = 116, ring, 255. All three match the comment, and the browser read 0.
- **D4 closed.** `the_page_pins_the_navigation_row_and_the_new_control_ids` reads `NAV` from the served page, holds its six entries and requires both button tags, the select and both help sentences.
- **D5 closed.** `magRotated` drives `#toggle-mag` at 30 degrees through the general branch. The direct 270 compares drawn bytes against an independently assigned 270, as the mutation above shows.
- **S1 to S4 and N1, N2 and N4 from pass 1.** The AC16 checks match the full refusal and removal sentences. The +26 row is renamed, and the floor tie is pinned on `lensSamplePoint`, which the drawing now maps through. AC14 is relabelled. The linear clause prints open evidence and goes red if a selector appears, so it can never pass. The More paragraph moved to One to one, names the rotation sentence and drops the unreachable MPR claim. The `layoutViewport` comment, the tile sentence ("removed") and the lens-move offset are updated.
- **Duplicate top-level declaration scan:** `dupscan.mjs` from the canonical checkout, no duplicates, exit 0.
- **Runs**, with `CARGO_TARGET_DIR=ocelli-wt/target-f283b-rev`, on the restored tree:
  - `cargo test -p ocelli-folder-viewer`: 635 passed, 0 failed.
  - `cargo test -p ocelli-viewport`: 111 passed, 0 failed.
  - `cargo clippy -p ocelli-folder-viewer --all-targets -- -D warnings`: clean.
  - `cargo fmt --all --check`: 0.
  - `npm run lint`: 0. `npm run typecheck`: 0.
  - `npx vitest run examples/folder-viewer`: 587 passed, 9 files.
  - `bin/ocelli.sh gate viewer-browser`: ALL GREEN, exit 0.
  - `python3 scripts/guard_census.py`: OK, 1769 refusals in 105 files, all claimed.
  - `bin/ocelli.sh gate guards`: ALL GREEN. `bin/ocelli.sh gate docs`: ALL GREEN.
  - `python3 scripts/prose_check.py`: OK, 2107 files.
  - The gate runs created `target/` at the worktree root, and I removed it. git status is as found apart from this report.

F-283 slice B, pass 2: 1 defect, 3 smells, 2 nitpicks.

Verdict: not clean. D1 is a regression from the D2 fix. After a placement the lens button reads unpressed and takes two presses to remove the lens, against the plan, the More text and the button help, and the suite asserts the re-arm as correct.
