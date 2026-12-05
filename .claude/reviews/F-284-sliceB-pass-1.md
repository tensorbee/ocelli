# F-284 slice B, review pass 1: 5 defects, 7 smells, 4 nitpicks, verdict not clean

HEAD 8f33e7d3 on base e932dbf8, worktree `ocelli-wt/f284`, branch
`work/f-284-glm-s49`. I reviewed `git diff e932dbf8 HEAD`, 15 files, against
`.claude/plans/F-284-design.md` Scope items 1 to 3, the acceptance inventory,
Approach, the Tests table and every Lead rulings section, slice A2's and the
sculptor push's included. Slice B's rows are the page and browser halves of
AC1 and AC2, AC4, AC5 and AC7, with AC8, SH1 and SH2 riding the same suite. I
read page.html by grep and bounded ranges only.

## The marks.mjs hang

`node examples/folder-viewer/tests/browser/marks.mjs` run alone, each under a
wrapper that killed only the process group it started:

| Tree | Result |
|------|--------|
| HEAD 8f33e7d3 | Hung. Killed at the 900 s limit with node, the viewer and Chromium all at 0.0% CPU |
| Base e932dbf8, detached worktree | Exit 0 in 20 s |
| Sprint tip 9ecf2679, detached worktree, own wasm and core builds | Exit 0 in 15 s |

Inside `bin/ocelli.sh gate viewer-browser` on HEAD it hangs the same way: the
gate passed every suite up to changed.mjs, then marks.mjs sat at 0% CPU for
6 minutes and I stopped the gate's process group.

**Where it waits.** `observePendingSaves` (marks.mjs 837), the last observer.
It routes `**/mark-documents.mjs` and holds the request (856), clicks Save
marks, then runs `await waiting` (867), a promise that resolves only when that
route handler runs. Nothing bounds that await. The route never runs on HEAD.

**Why.** The slice's `readFolder` now awaits both modules before `beginOpen`
(page.html 5330-5331, `await loadLibrary()` and `await loadMarksModule()`), as
Scope 3 and AC8 require. `loadMarksModule` (11766) memoizes `marksModuleLoad`,
so the import happens at folder open and Save marks' own `await
loadMarksModule()` (11835) sends no request. A scratch Playwright probe on the
release viewers proves it. On HEAD there is 1 request for mark-documents.mjs
after the synthetic open and before Save, and a route installed after that
never fires within 10 s while Save completes ("Saved 1 mark and 0 key images
in 1 file."). On the base there are 0 requests before Save, and the route
fires at Save.

**A second suite breaks for the same reason.** conformance.mjs fails on HEAD
(exit 1, twice) and passes on the base (exit 0). Its "aborted" row holds
`**/lib/ocelli-core/index.js` and expects the folder to open and paint first
(conformance.mjs 494-500). On HEAD the open now waits for that held import, so
`openPage`'s wait for "1 series." times out at 20 s (conformance.mjs 232).
Every other suite after marks.mjs passes when run alone in the gate's order (D4
below).

So the hang is not a page deadlock. The F-284 diff removed the window both
observations hold open, and the S46 suite has no timeout on the await that
assumes it. See D4.

## Defects

| ID | Finding |
|----|---------|
| D1 | **An ETDRS grid stops all history on its image, and the next rebuild deletes the grid and every mark drawn after it.** `placeEtdrs` (page.html 9626-9656) never sets `rowSpacing` on the note, and the record builder refuses an ETDRS group without one (mark-documents.mjs 773). `marksToRecord` refuses the whole record when one mark refuses, so every later `commitMarks` (10718) on that image returns null and pushes nothing. Measured in the browser through the same `addNote` call `placeEtdrs` makes: length drawn, depth 1. Grid added, notes 2, depth 1. Rect drawn, notes 3, depth 1. One Ctrl+Z leaves 0 notes: the grid and the rect, which never had an entry, are gone with the length. Any rebuild does the same, because `rebuildNotes` (10660) rebuilds `notes` from the records only. AC5's ETDRS row and P3-D7 put the placement's row spacing in the record. The unit row passes `rowSpacing: 0.7` by hand, so it cannot see that the page never supplies it. |
| D2 | **Save marks deletes the unsaved kinds from the store, and the next rebuild deletes them from the page.** The refresh (page.html 11926-11949) builds each image's record from `SAVED_KINDS` notes only, so an angle on a saved image leaves the record. Measured: an angle and a length on slice 0. Save says "Saved 1 mark ... 1 angle mark was not saved". The record holds 1 group and the view still shows both. A probe placed on slice 1 commits and rebuilds, and the angle is gone. Scope 3 has the refresh only add the `REPORT` item to each saved mark's record. A drawn mark the user was told was not saved should not vanish on the next edit elsewhere. |
| D3 | **A saved spline or livewire loses its `report` on any rebuild.** `markToRecordGroup` returns early for spline (mark-documents.mjs 740-751) and livewire (752-763), before the `REPORT_ITEM` branch, so neither group carries the saved report. A node probe: `markToRecordGroup` then `recordGroupToMark` returns `report` undefined for both, and `2.25.99` for a contour. The view keeps `report` only until the note is rebuilt: a push, a control point edit or an undo past the save. After that, Load marks' replacement filter no longer recognises the mark. AC5 lists "a lost `report`" as a rejected implementation, and both kinds are in `SAVED_KINDS`. |
| D4 | **The viewer-browser gate cannot pass: two existing S46 suites break, one by hanging.** These are marks.mjs's pending-save observation and conformance.mjs's aborted row, as in the hang section. SH3 requires every existing suite to pass with its local expectations unchanged. The await that breaks them is required by Scope 3, AC8 and the pass 3 ruling P3-S1. This needs a lead ruling: either move the held request each observation uses to a request that still happens after the await, or retire that observation, with the reason recorded. Each observation's await should also get a bound, so a broken premise fails instead of hanging. |
| D5 | **The undo and redo buttons are enabled on an empty stack before a folder opens, and a press says the build is missing when it is not.** The closing `syncHistoryButtons()` (page.html 14944) runs before either module is loaded, and `buildsReady()` is false, so both buttons are enabled. Measured with the library served: before any folder, `undo-button` and `redo-button` are both enabled, and pressing Undo prints "Undo needs the library build. Run npm run build in the repository, then start the viewer again." Ctrl+Z does the same. AC7 rejects "a button that stays enabled on an empty stack". AC8's sentence is for an absent build, not one that has not loaded yet. |

## Smells

| ID | Finding |
|----|---------|
| S1 | **The AC5 browser row covers a fraction of the plan's list.** Missing are the ETDRS cases, both the round trip and the spacing s against t case. The header calls this a fixture limit, but no isotropic fixture was added. Also missing: control points moved on the splines, a BSpline (the first spline uses the default type), a livewire with three anchors, the bidirectional and the length read before their replies, the two no-UID images, undo to empty and redo to full (the walk stops at the cap row's leftover probe), and save, undo, redo, then load with no duplicate. The rect is drawn from (80, 20) to (90, 12), its lower left, not its lower right. Colour and size never vary, so their checks cannot fail. Mutation M6 (rebuilt notes drop `size`) and M7 (recolour not committed) both stayed green. |
| S2 | **The AC2 rows do not test what the plan states.** The first case does not check that points land on the cursor circle's edge, that they follow the insertion rule, or that the area label is the new contour's. It checks min y moved by 0.03 and a fresh revision. The orientation rows assert that the area shrinks, which the plan does not say. Under the reference's midpoint rule the area can grow on an external push: ring (0,0) (50,0) (100,0) (100,100) (50,100) (0,100) pushed from (50,105) at radius 10 gives area 10000 to 10065. That is why the press points had to be tuned. The "first point" check uses `find` within 1e-6, and each drawn loop closes on its start point, so the closing duplicate satisfies it. Neither row pins "as drawn": I mutated the built `sculpt.js` to skip the reverse-back (`return spaced`), so a counter-clockwise ring comes back clockwise, and marks-history.mjs stayed green. The unit row at sculpt.test.ts 903 does catch it. The header's "drawn first point first" is false: the store rotates the ring as the reference does. Out of 6569 random pushes of the store, the first point was never lost when outside the cursor, in either orientation. With a neighbour within 1 px, both orientations drop it equally through the minSpacing floor. Also missing: the spline undo's request count, and the save-then-push case. |
| S3 | **The undo and redo buttons never undo or redo in the suite.** Mutation M13 made the button call `undoAnnotations` only when the build is absent, and the suite stayed green. AC7's "undo and redo like the keys" and "a press during a live drag" are not driven: the live-drag case presses the chord, not the button. |
| S4 | **The record builder's unit rows skip kinds.** There is no round-trip row for contour, ellipse, circle, Cobb, arrow, height or probe, and no `report` round trip. The Tests table asks for "per kind one row", and a report row would have caught D3. |
| S5 | **The docs fall short of SH4.** Use page line 875 still says "six new controls", and the Use page describes neither the eraser, the sculptor nor the undo and redo buttons. README (762) and the More row do not say that undo, redo, the eraser and the sculptor need the library build. The More row and README otherwise match the behaviour. |
| S6 | **The eraser and the sculptor measure from a clamped point, not the click.** `eraseNear` (9971) and `sculptBegin` and `sculptMove` map `clampedImagePoint(vp, event)` back through `imageToClient`. A press outside the picture is measured from the nearest edge point. So a mark on the edge can be erased by a click more than 10 client px away from it, against Scope 1's "within 10 client CSS pixels of the click". Found by inspection. |
| S7 | **The sculptor's target is not limited to the radius.** `sculptTarget` (10004) takes the nearest freehand or spline at any distance. A drag that starts with no mark within the radius and moves onto a contour pushes it. Scope 2 says "A drag that starts with no mark within the radius does nothing". cornerstone 5.8.2's `getClosestFreehandToolOnElement` also takes the closest at any distance, so this needs a lead ruling on which wins. The suite's row is a click, which cannot tell them apart. |

## Nitpicks

| ID | Finding |
|----|---------|
| N1 | The internal push comment says the press at (30.6, 61) is "on the mark's hit band". It is 1 image px, 7.39 client px, off the edge, and mutation M10 shows it reaches the push only through `onPointerDown`. |
| N2 | The `undo-button` help says "on this study". The history is per open folder. |
| N3 | `markHistoryChanged` (10757) marks every record's study changed on an undo or a redo, not only the study the entry touched, so the next Save rewrites studies nothing changed. |
| N4 | Approach 4 and the Tests table say the rebuild extends `groupToMark`. The slice adds a separate `recordGroupToMark` (mark-documents.mjs 852). It is defensible, because the save path stays byte-shaped, but the plan wording should follow. |

## Mutations

Each was applied alone to page.html with a scratch script, the release viewer
rebuilt, `node examples/folder-viewer/tests/browser/marks-history.mjs` run,
and page.html restored with `git checkout`.

| Mutation | Result |
|----------|--------|
| M1 the `onPointerDown` eraser route disabled | Red, the off-band erase row times out (marks-history.mjs 315) |
| M2 `draft` dropped from `historyLocked` | Red, "undo ran while a draft was open" |
| M3 `undoButton.disabled = false` | Red, "the undo button sat enabled on an empty stack" |
| M4 the in-flight guard dropped from the key branch | Red, "undo ran during a live drag" |
| M5 `marksNear` over every image's notes | Red, "the near-nothing click committed an entry: 5 after 4" |
| M6 the rebuilt note drops `size` | Green (S1) |
| M7 `chooseColor` commits nothing | Green (S1) |
| M8 the sculptor radius never shrinks | Red, "the clockwise ring lost its drawn first point" |
| M9 the eraser's absent-build guard removed | Red, the absent-build row times out (813) |
| M10 the `onPointerDown` sculptor route disabled | Red, "the internal push moved nothing" |
| M11 the `bindShape` eraser route disabled | Red, the paired-click row times out (348) |
| M12 the `bindShape` sculptor route disabled | Red, "the spline push moved no control point" |
| M13 the undo button undoes only without the build | Green (S3) |
| Built `sculpt.js` skips the reverse-back | Green (S2), dist restored and core rebuilt |

## Verified clean

- **AC4.** 51 probes from a fresh store hold exactly 50 entries, and 50
  undos leave 1 mark, the first probe. That count follows from the cap by
  hand.
- **AC8 and SH1.** The four named sentences are reported with the build
  refused, and the remote frame refuses the new controls by name with the
  local marks kept.
- **SH2.** The sampled grey bytes are identical across the erase and push
  rows. `grep -c requestAdapter page.html` is 0.
- **SH3 registration.** marks-history.mjs is in the viewer-browser arm after
  marks-tools.mjs and in the gate's list at bin/ocelli.sh 70.
- **The page owns no sculpt or erase arithmetic.** `nearGeometry`,
  `marksNear`, `sculptRadius` and `sculptMove` only map image to client and
  back, then call `markNearGeometry` and `sculptPush`. The radius rule matches
  `CircleSculptCursor.js` 25-26 and `updateToolSize` 31-37 with
  `distancePointToContour`'s vertex distance, and it is fixed at the press, as
  the reference fixes `toolSize` while active.
- **The store keeps a ring's first point under both orientations.** See S2:
  0 asymmetric results in 6569 random pushes.
- **Duplicate top-level declaration scan:** `dupscan.mjs` from the canonical
  checkout, no duplicates, exit 0.
- **Runs**, with `CARGO_TARGET_DIR=ocelli-wt/target-f284-rev`, on the
  restored tree:
  - `cargo test -p ocelli-folder-viewer`: 632 passed, 0 failed.
  - `cargo clippy -p ocelli-folder-viewer --all-targets -- -D warnings`: clean.
  - `cargo fmt --all --check`: 0.
  - `npm run lint`: 0. `npm run typecheck`: 0.
  - `npx vitest run packages/core`: 1261 passed, 61 files.
  - `npx vitest run examples/folder-viewer`: 561 passed, 8 files.
  - `node examples/folder-viewer/tests/browser/marks-history.mjs`: exit 0 in
    10 s.
  - `bin/ocelli.sh gate viewer-browser`: hung in marks.mjs, stopped by me
    after 6 minutes idle. The suites after it, run alone in the gate's order,
    all exit 0 except conformance.mjs, which exits 1 (D4).
  - `bin/ocelli.sh gate docs`: ALL GREEN.
  - `python3 scripts/prose_check.py`: OK, 2099 files.
  - The browser runs created `target/f216-runs` at the worktree root, which
    serve.rs writes, and I removed it. The base and tip worktrees and their
    target directories are removed. git status is as found apart from this
    report.

F-284 slice B, pass 1: 5 defects, 7 smells, 4 nitpicks.

Verdict: not clean. D1 to D3 lose marks or report identity without a word to
the user. D4 keeps the gate from passing and needs a lead ruling. D5 states
a false refusal.
