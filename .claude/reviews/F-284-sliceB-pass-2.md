# F-284 slice B, review pass 2: 1 defect, 6 smells, 4 nitpicks, verdict not clean

HEAD fa48548e on base e932dbf8, worktree `ocelli-wt/f284`. I reviewed the two
fix rounds, bafd1f4d (pass 1's D1 to D5) and fa48548e (S1 to S7 and N1 to
N4), against `.claude/reviews/F-284-sliceB-pass-1.md`, the acceptance rows in
`.claude/scratch/F-284-sliceB-extract.md` and "Lead rulings after slice B
review pass 1" at the end of `.claude/plans/F-284-design.md`. I read page.html
by grep and bounded ranges only.

## The hang

The hang is gone. marks.mjs exits 0 in 43 s on its own, conformance.mjs in
14 s, marks-history.mjs in 9 s, and `bin/ocelli.sh gate viewer-browser` is
ALL GREEN in 478 s with all three passing inside it. The new waits are
bounded and fail by name: `bounded(name, promise, ms)` in both suites, the
download waits at marks.mjs 912 and 931, the polling loop for the second
write, and the aborted row's three waits. Pointing the aborted row's route at
a path the page never asks for turns it red with "aborted: the open never
reached the held library import" in 43 s, not a hang.

What the rewritten rows now prove is a different question, and it is D1.

## Defects

| ID | Finding |
|----|---------|
| D1 | **Neither rewritten observation still proves what it proved on the base, against the ruling's "each keeps what it proved before" and "neither suite's expectation is weakened".** *marks.mjs, pending saves.* On the base the Save click waited on the lazy import, the user drew or switched folders inside that window, and the row proved the save snapshots after the import and that a folder switch drops it: same folder count 2 at column 10, switched folder `files === 1` and `pendingFiles === 0`. On HEAD `saveMarks` (page.html 11889) has only `await loadMarksModule()`, which resolved at folder open, so the save finishes before the next edit. The row awaits "Saved 1 mark ..." before it draws. The held Playwright `download` holds nothing in the page, because the bytes are already written by `downloadDocument`. The expectations changed to count 1, `files === 2` and `pendingFiles === 1`, and the comment's "the held write is the pending save, visible while the user keeps editing" is not what happens. Mutation: deleting the `if (generation !== currentGeneration) return;` after the module await in `saveMarks` stays green (marks.mjs exit 0). *conformance.mjs, aborted.* The base row held the lazy import inside `fetchChecks`, so the old check was busy across the second open, and proved that a null entry from a left generation continues `pumpChecks` (page.html 13708-13711) and hands the loop to the new due report. The new row holds the import before `beginOpen`, so no check is busy and only an abandoned open is observed. Mutation: replacing that `continue` with `break` stays green (conformance.mjs exit 0), so the loop hand-off this row guarded has no row now. The branch is still reachable through an aborted `/conformance` or `/file` fetch. This needs a lead ruling: either hold a request that still opens the window (for the checks loop, the check's own `/conformance` or the `/file` repost), or retire each observation with the reason recorded, since the save no longer has a pending window. Either way the comments should say what the row proves. |

## Smells

| ID | Finding |
|----|---------|
| S1 | **The undo button press during a live drag is not observed.** The row at marks-history.mjs 782-793 holds a pan press, presses the chord, then clicks `#undo-button`. Mutation: the button handler's `historyLocked()` guard reduced to `draft` stays green. So the click never undoes during the drag, whatever the guard says, and AC7's "a press during a live drag" for the button is unproved. The chord half is proved, pass 1 M4. |
| S2 | **The orientation rows still do not pin "as drawn" or the clockwise normalisation (AC2).** The rows now assert a closed ring and the drawn first point kept as a body vertex, and they dropped the area-shrinks claim, which is right. But in the built `packages/core/dist/sculpt.js`, skipping the reverse-back (`return spaced`) stays green, and so does dropping the normalisation (`const reversed = false`). AC2's test column asks the browser case to read the points, so a counter-clockwise ring pushed on the far side or returned in reversed order should fail here, not only in `sculpt.test.ts`. Comparing the pushed ring's signed area sign with the drawn ring's, and checking that the pressed vertex moved away from the cursor, would catch both. |
| S3 | **A recolour's commit is still untested (pass 1 M7).** Removing `commitMarks` from `chooseColor` (page.html 11670) stays green. The kinds row draws in two colours but never recolours a selected mark, and AC3 lists recolour as one entry. |
| S4 | **Round 1's Load marks change has no row.** `readDocuments` now puts every image the replacement filter changed, `filtered` (bafd1f4d), not only emptied ones. That is a real fix, so a partly replaced image's record drops the replaced groups. But reverting it to `if (!kept.length && list.length)` stays green, and the commit message does not name it. |
| S5 | **The sculptor pushes a contour outside the picture, and S6's fix widens it.** A scratch probe drew a loop from x 118 to 126 on the 128 column synthetic, pressed inside it at x 125 and dragged to x 140. On HEAD, 21 points land past x 128, the largest at 129.52, and the label reads 29.47 mm², which includes area outside the image. With `pressClientPoint` reverted to the clamped point, 12 points land past x 128, the largest at 128.99. So the defect predates round 2, and round 2's unclamped `sculptMove` (page.html 10072) makes it larger. Every other drag keeps a mark inside the image ("a dragged mark stayed inside it", marks.mjs). S6 was only about the press. The move can keep the clamp, or the pushed ring can be clamped to the image. This needs a lead ruling, because Scope 2 is silent about it. |
| S6 | **The docs carry the sculptor difference in one place out of three.** The More row names the S7 difference from cornerstone3D 5.8.2 with its reason. README (around 722) and use.html (875) do not. use.html says that the eraser and the sculptor need the built `packages/core/dist`, but for Undo and Redo it only says the page awaits the build before a folder opens, not that the buttons need it and say so. README says what all four do and that all four need the build. |

## Nitpicks

| ID | Finding |
|----|---------|
| N1 | `mark-documents.d.mts` declares `recordGroupToMark` returning `{ mark: Mark }`, and `Mark.tracking` is required. The function sets `tracking` only when the group carries a TRACKING_UID (mark-documents.mjs 945), so the declared shape overstates what comes back. `groupToMark` has the same mismatch from phase 1. |
| N2 | marks-history.mjs waits use Playwright's unnamed 30 s timeout. Reverting D2 failed as `page.waitForFunction: Timeout 30000ms exceeded` at observeKinds 1111, before the named unsaved-kind row ran. It is red, so the D2 revert is caught, but the failure does not name its premise. The ruling covers only marks.mjs and conformance.mjs. |
| N3 | The internal push row's arc check accepts gaps up to `0.25 + 1e-6`, so an exact 0.25 rad stepping, which AC2 rejects, passes it. Only `sculpt.test.ts` tells the two apart. That is fine, but the browser comment's "the stated arc rule" claims more than it checks. |
| N4 | The round 1 commit says the clean `npx tsc --build --force` failed with 33 errors. With 8f33e7d3's `mark-documents.d.mts` and test file restored, I measured 27. |

## D1 to D5 of pass 1, each fix reverted once

Each revert was applied alone with a scratch script, the suite run, and the
file restored with `git checkout` (built `dist` files from a backup, md5
checked).

| Pass 1 | Revert | Result |
|--------|--------|--------|
| D1 | `rowSpacing: row` dropped from `placeEtdrs` | Red, "the grid's row spacing read null, not 0.5" |
| D2 | the refresh skips the unsaved kinds again | Red, the kinds row's undo walk times out at marks-history.mjs 1111 (N2) |
| D3 | the REPORT item skipped for spline and livewire | Red, vitest `carries_the_saved_report_on_a_spline_and_a_livewire` |
| D4 | route pointed at a path never requested | Red by name, "aborted: the open never reached the held library import". See D1 for what the rows prove |
| D5 | buttons enabled before open, as before | Red, "the undo button sat enabled before any folder opened" |
| D5 | the sentence said while the build is pending | Red, "Ctrl+Z before any folder opened said ..." |

D1, D2, D3 and D5 are closed. D4's hang is closed and its proof is D1 above.

## S1 to S7 and N1 to N4 of pass 1

- **S1** mostly closed: the kinds row walks B-spline and Cardinal 0.7 with
  moved control points, the livewire's three anchors, the lower right rect,
  the pre-reply length and bidirectional, the XL text, two colours, undo to
  empty and redo to full, and save, undo, redo, load with no duplicate. The
  ETDRS and no-UID images have their own rows. Pass 1 M6 (rebuilt note drops
  `size`) is now red. M7 is still green (S3).
- **S2** partly closed. I checked the internal push row by hand against
  `packages/core/src/sculpt.ts` (the sculptor rule is there, not in
  `annotation-state.ts`). The radius is fixed at the press as
  `min(min(w, h) / 24, nearest drawn vertex)`, matching `sculptRadius` and
  `SCULPT_MAX_RADIUS_DIVISOR = 24`. Every vertex the final push leaves sits at
  or outside the circle, because `walkIntersections` counts `< radius` as in
  and the arc samples are placed at exactly `radius`, so the nearest pushed
  point is exactly the radius from the drag's end. The samples step by
  `|a0 - ae| / ceil(|a0 - ae| / 0.25)`, which is at most 0.25 rad. The label
  is the shoelace area in image px times 0.7 x 0.5 = 0.35 mm² per px, per
  PS3.3 10.7.1.3's row then column Pixel Spacing, within the two-decimal
  rounding of 0.005. The spline undo's single request and save-then-push are
  added. The orientation rows remain S2 above.
- **S3** closed for the buttons themselves: "undo only without the build" is
  now red ("the undo button did not undo like the key"). The live drag half
  is S1 above.
- **S4** closed: unit rows for contour, ellipse, circle, Cobb, arrow, height,
  probe and the spline and livewire report.
- **S5** partly closed (S6 above).
- **S6** closed for the press: reverting `pressClientPoint` to the clamped
  point is red, "the press outside the picture erased from the clamped edge
  point". The move is S5 above.
- **S7** closed and matches the ruling. `sculptTarget` returns a target only
  when its nearest drawn vertex is within `sculptMaxRadius`. Since the press
  radius is the smaller of that maximum and the nearest vertex distance, this
  is exactly "a freehand or spline within the radius". Reverting to `return
  best` is red, "the far drag pushed the contour". The More row states the
  difference and its reason.
- **N1** closed (comment), **N2** closed (help sentence, preview.rs pinned),
  **N3** closed: reverting `markHistoryChanged(previous)` is red, "the save
  after the undo wrote ... 2 files". **N4** closed (plan wording).

Further mutations on round 2's subjects: the press radius fixed at the
maximum is red ("the pushed boundary nearest the cursor sits 29.54 client px
away, not on the 8.035 px circle"). Dropping the arrow COMMENT read in
`recordGroupToMark` is red in vitest `round_trips_an_arrow_with_its_label`.

## The mark-documents declarations

Every export of `mark-documents.mjs` has a declaration: TRACKING_PREFIX,
SAVED_KINDS, DOCUMENT_CLASSES, froundPoints, markToGroup, groupToMark,
markToRecordGroup, marksToRecord, markToRecord, recordGroupToMark,
groupTrackingUid, changedGroups, buildDocuments, readDocument,
placeDocuments, rememberReport, stableTracking and notePartialReports. The
new signatures match the bodies: `marksToRecord(marks, img?)` returns null
when any mark refuses, `changedGroups` returns `{ changed, kept }` of UIDs,
and the `Mark` fields the builder reads (`color`, `size`, `splineType`,
`anchors`, `report`, `rowSpacing`) are all declared optional. The one
mismatch is N1. `npx tsc --build --force` exits 0 on HEAD.

## The arrow label on Load marks

Confirmed with a node probe. `markToGroup` writes the arrow's COMMENT
("to lesion"), and `groupToMark` (mark-documents.mjs 603) restores `text` only
for the text kind, so Load marks brings an arrow back without its label. That
is F-263 phase 1 behaviour in a function this slice does not change, and no
F-284 acceptance row covers Load marks restoring labels. F-284 does not own
it. Round 2's fix covers only the undo record (`recordGroupToMark`), so after
this story an arrow keeps its label through undo and loses it through save
and load. It should be filed as its own story against `groupToMark`. I found
no backlog row for it.

## Verified clean

- `cargo test -p ocelli-folder-viewer`: 632 passed, 0 failed.
- `cargo clippy -p ocelli-folder-viewer --all-targets -- -D warnings`: clean.
- `cargo fmt --all --check`: 0.
- `npm run lint`: 0. `npx tsc --build --force`: 0.
- `npx vitest run packages/core examples/folder-viewer`: 1830 passed, 69
  files.
- marks.mjs exit 0 (43 s), conformance.mjs exit 0 (14 s), marks-history.mjs
  exit 0 (9 s), each on its own.
- `bin/ocelli.sh gate viewer-browser`: ALL GREEN, 478 s.
- `bin/ocelli.sh gate docs`: ALL GREEN.
- `python3 scripts/prose_check.py`: OK, 2100 files.
- Duplicate top-level declaration scan: no duplicates, exit 0.
- The browser runs created `target/f216-runs` and
  `target/f245-launcher-debug` at the worktree root, which I removed. Every
  mutation was restored and git status is as found apart from this report.

F-284 slice B, pass 2: 1 defect, 6 smells, 4 nitpicks.

Verdict: not clean. D1 needs a lead ruling on what the two S46 observations
should hold now that the folder open loads both modules. S5 needs a ruling on
whether a sculpted contour may leave the picture.
