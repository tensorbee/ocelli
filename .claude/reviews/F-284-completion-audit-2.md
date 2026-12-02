F-284 completion audit 2: 0 defects, 1 smells, 3 nitpicks, 2 open rows.

Audited tree: work/f-284-c-glm-s49 at fbdcac83, tree 7e60e0e5. Read only, apart from this file and transient page.html mutations, each restored with `git checkout` (the tree is clean of tracked changes). Commands, all exit 0: `npx vitest run` (2009 tests), `npm run lint`, `npx tsc --build --force`, `npm run build --workspace packages/core`, `marks-history.mjs` alone (every row, including the seven new seen lines), `marks-tools.mjs` alone, `python3 scripts/prose_check.py`, `bin/ocelli.sh gate docs` (ALL GREEN), and the duplicate scan of page.html (no duplicate top-level declaration). `python3 scripts/verify_ledger.py assert` fails, no record at tree 7e60e0e5. Every viewer started was stopped by its own PID through the suite's `stopByPid`. No `target/` was left at the worktree root.

Verdict: not completable yet. No defect remains, but the user-facing smell from audit 1 is still open, and the coordinator still owes the bounded review pass, the feature profile and the verify record (SH3, SH5).

## Audit 1 findings

| Finding | Status | Evidence |
|---------|--------|----------|
| D1, More row stale tail | Closed | `examples/folder-viewer/src/more.html:155` ends at the spline caveat. "Rotation and the placed lens still need controls" is gone, and the row no longer contradicts "planar rotate and the placed lens are controls now" |
| D2, feature-availability.md | Closed | `docs/lld/feature-availability.md:3` carries F-284, Last updated 2026-11-29, the paragraph at `:227-234` gives tiers A, B and C the same answer, the dist refusal and the remote refusal. The remote half matches the page (`page.html:4871`, `:4879`, `:13423-13424`). See N2 for two loose words |
| D3, record builder in the LLD | Closed | `docs/lld/public-api.md:349-382` describes `markToRecordGroup`, `marksToRecord`, `recordGroupToMark`, `groupTrackingUid` and `changedGroups`, checked against `mark-documents.mjs:706-1015`: the refusals, the drawn-order paths, the full doubles, no `mark.result`, the IMAGE child omitted on either empty UID, the whole-record refusal, the tracking UID structural comparison. The code block at `public-api.md:426-465` matches `annotation-state.ts:48`, `:159-163`, `:204`, `:223-226` and `sculpt.ts:358-365`, `:1007-1015` exactly. See N2 for `markToRecord` |
| S1, rebuilt grid's side unpinned | Closed | `marks-history.mjs:3028-3083`, an Image Laterality L image, undo and redo, the stored side and the readout read. Red when the helper call is replaced by `""` (M1) and by `etdrsImageLaterality(null)` (M1c), both at `:3051`. See N1 for the case it does not reach |
| S2, new exports absent from user docs | Open, carried as S1 below | The fix commit touches neither `use.html` nor `more.html`, and `grep` finds none of the seven exports in README.md, use.html or more.html |
| N1, rebuild side flag | Closed | `page.html:11844-11846` computes `laterality` from the record's image and passes `laterality === "L"`, as placement does |
| N2, README overlong line | Closed | `README.md:750-753` rewrapped |

## Acceptance inventory

| Row | Declared evidence | Where | Disposition |
|-----|-------------------|-------|-------------|
| AC1 | Browser case plus unit near cases | `marks-history.mjs:387-540`, the restored label at `:405-418` and after the undo. `sculpt.test.ts` near cases | Satisfied. The open label clause is closed: the label before the erase must start "35.00 mm" and the restored label must equal it. Red with the rebuild's `remeasure` dropped (M7) |
| AC2 | Browser sculptor rows, unit push rings | unchanged from audit 1 | Satisfied |
| AC3 | Browser walk, guards, in-flight replies, folder open, key-image read after undo | walk at `:2201` onward, (a) `:3323-3473`, (b) and (d) `:3224-3290`, (c) `:3085-3170`, (e) `:3172-3217` | Satisfied. Each audit 1 clause now has a row, and each row goes red under its mutation (table below). On "a refused change pushes none": the implementer's near-nothing click (`:477-497`) is not a refused change, because the eraser finds nothing and no change is attempted, so it does not answer the clause in its own words. The clause is met by other evidence already in the tree. `annotation-state.test.ts:224-237` and `:300-318` assert that a refused put and a refused batch return null with `undo` unchanged. In the browser, the refused sculptor press under a held grip (`marks-history.mjs:1648-1651`) and the far sculpt drag that the S7 ruling refuses (`:847`) each read the depth unchanged. The page's own refusal sentences, such as "A spline keeps three control points." (`page.html:10724-10726`), have no depth row, but they return before any commit, so no entry can be pushed there |
| AC4 | Browser 51 changes, unit cap | unchanged | Satisfied |
| AC5 | Browser kinds walk, unit builder rows | unchanged | Satisfied |
| AC6 | Measured bound in source and a permanent test | unchanged | Satisfied |
| AC7 | Buttons on both stacks, press during draft and drag | unchanged, plus the held handle-move press at `:3199-3212` | Satisfied |
| AC8 | Absent build | unchanged, the run prints "absent build sentences named" | Satisfied |
| SH1 | Remote refusals | the run prints "remote refusals named, local marks kept" | Satisfied |
| SH2 | Grey bytes and grep | the run's final line, "the drawn grey bytes are unchanged" | Satisfied |
| SH3 | `bin/ocelli.sh gate viewer-browser` exit code | registration at `bin/ocelli.sh:70` and `:375` | Open, the coordinator's. Only marks-history.mjs and marks-tools.mjs were run here. The gate needs a run at the completion tree in the feature profile |
| SH4 | More snapshot check and a read of the three documents | `more.html:155`, `README.md:748-772`, `use.html:987-988` | Satisfied by the read. The row now states the delivered controls, the fifty-entry history, the dist need, the sculptor's 5.8.2 difference and the spline caveat, with no story ID in the sentence. No "More snapshot check" instrument exists in the tree, and F-263 and F-283 closed against the same wording. The completion entry should say so |
| SH5 | Existing suites on the final tree | none at tree 7e60e0e5 | Open, the coordinator's, with SH3 |

## New rows, mutation results

Each mutation was applied to `examples/folder-viewer/src/page.html`, the release viewer was rebuilt by the suite's own `ensureViewerBinary`, the named row was run through a scoped driver that imports the suite's exported `observe*` functions, and the file was restored with `git checkout`. Unmutated, the same driver ran every new row green.

| Id | Mutation | Row | Result |
|----|----------|-----|--------|
| M1 | `noteFromGroup` side helper replaced by `""` (`page.html:11844`) | laterality | Red, "the placed grid's side read "", not L" (`:3051`) |
| M1c | helper given `null`, audit 1's S1 ask | laterality | Red, same line |
| M1b | helper reads `displayedImage(activeViewport())` | laterality | Green, see N1 |
| M2 | the `/measure` reply matched by tracking UID, revision check dropped (`page.html:12117-12118`) | inflight | Red, "the late reply moved the label to "10.8 mm"", case 1, so the held post really is the move's |
| M3 | `nextNote += 1` dropped from `noteFromGroup` (`page.html:11828`) | inflight | Red, "the rebuilt note reused the erased note's id 4", case 3 |
| M4a | `deleteSelected`'s commit dropped (`page.html:12757`) | entries | Red, Delete committed 0 |
| M4b | `chooseSize`'s commit dropped (`page.html:12873`) | entries | Red, the size change committed 0 |
| M4c | the spline add's commit dropped (`page.html:10717`) | entries | Red, the add committed 0 |
| M4d | the spline delete's commit dropped (`page.html:10730`) | entries | Red, the delete committed 0 |
| M5a | the key branch's `move \|\| grip \|\| drag` guard dropped (`page.html:13427`) | guards | Red, undo ran during the handle move |
| M5b | `historyLocked`'s `move \|\| grip \|\| drag` dropped (`page.html:11992`), so only the button is unguarded | guards | Red, same line, so the focused-button Enter really reaches the button path |
| M6a | the load's batch put replaced by one `putAnnotation` per image (`page.html:13324`) | load | Red, "committed 2 entries, not one" |
| M6b | `applyHistory` clears `keyImages` | load | Red, but at the premise "the unflag left 1 key images" (`:3259`), not at `:3285`, see N3 |
| M7 | the rebuild's `remeasure` loop dropped (`rebuildNotes`) | eraser | Red, the label before the erase read "" |

No new row was found that cannot fail.

## Hand values recomputed

The synthetic writes Pixel Spacing `0.7\0.5` (`examples/folder-viewer/src/synthetic.rs:43`), which PS3.3 C.7.6.2.1.1 orders row spacing, then column spacing: 0.7 mm between rows, 0.5 mm between columns.

- 35.00 mm (`marks-history.mjs:405-418`): the rectangle runs (60, 60) to (70, 70), 10 columns times 0.5 = 5 mm by 10 rows times 0.7 = 7 mm, area 35 mm². Correct.
- 10.5 mm: (15, 30) to (15, 45), 15 rows times 0.7 = 10.5 mm. Correct.
- 10.8 mm: the end moved 5 columns, sqrt(2.5² + 10.5²) = sqrt(116.5) = 10.7935, which rounds to 10.8 at one decimal. Correct.
- 2.5 mm: (40, 30) to (45, 30) and (70, 30) to (75, 30), 5 columns times 0.5 = 2.5 mm. Correct.
- "0.8 image px, about 4 client px" (case 2's erase click at (41.5, 37)): 0.79 image px perpendicular. At the measured scale of 5.2753 client px per image px with aspect 1 by 1.4, that is 4.28 client px, inside the 10 px radius. Correct. Case 3's click at (72, 31) is 7.39 client px from its line, also inside, and uncited.
- (35, 28.75) and 1.57 screen px (`:3135-3140`): the uniform Catmull-Rom top segment at t = 0.5 gives (35, 28.75). At 21 samples per segment, the nearest ring vertex is 0.2975 image px away, which is 1.569 client px at 5.2753. Correct, and inside `SPLINE_ADD_DISTANCE_PX` = 6 (`packages/core/src/marks.ts:172`).
- 2.0 mm, outer temporal (`:3016-3027`): the isotropic fixture writes 0.5 mm, so 4 px is 2.0 mm, between the 1.5 mm and 3 mm radii, so it is in the outer ring. With Image Laterality L, positive x is temporal, matching marks-tools.mjs's "C 36 R 25 outer temporal" read. Correct.
- 8 client px (AC1's off-band press): 8 / 5.2753 = 1.517 image px, past the 6 px hit stroke and inside the 10 px radius. Correct.

## Smells

S1. Carried from audit 1 S2, still open and user-visible. `examples/folder-viewer/src/use.html:989-997`, the store sample, and `examples/folder-viewer/src/more.html:635-648`, the "Save, load, undo" API details, list only the pre-F-284 calls. `putAnnotations`, `removeAnnotation`, `refreshAnnotations`, `ANNOTATION_HISTORY_CAP`, `markNearGeometry`, `sculptPush` and `sculptExternal` are public `@ocelli/core` exports (`packages/core/src/index.ts:241-260`) and appear in no user-facing document, while `use.html:987` already describes the cap and the sharing they implement. Fix through `/implement-feature` section 7: extend both samples with the batch put, the removal and the refresh, and name the near and push functions where the Use book describes the library's geometry, then review.

## Nitpicks

N1. `marks-history.mjs:3028-3083` displays only the L image, so it cannot tell the record's image from the displayed one. M1b, reading `displayedImage(activeViewport())`, stays green. That read was the property the dd1f9a1a fix established. With left and right eye images in one folder, it would rebuild a grid with the wrong side when the undo runs while the other eye is shown. A second image with Image Laterality R, displayed during the redo, would pin it.

N2. `docs/lld/feature-availability.md:230` says "the history store mutates annotation records", but the store is immutable, returning a new state per call (`use.html:987`, `annotation-state.ts`). It should say "replaces". `:232`'s "the same refusal the other F-263 controls declare" leans on a refusal that the F-263 paragraph at `:211-225` does not state. `docs/lld/public-api.md:349-382` does not name the exported `markToRecord` (`mark-documents.mjs:833`), the single-mark form of `marksToRecord`.

N3. `marks-history.mjs:3253-3259`. The row unflags the key image after the two undos, so an undo that clears the key set goes red at the unflag premise (`:3259`) rather than at the stated assertion (`:3285`). The row still fails, but its message names the wrong step. Reading the key set right after the load's undo, with the flag set by the load alone, would make `:3285` the line that catches it.

## What the completion entry must record

Before completion (preconditions 1, 2 and 6):
- Fix S1 through `/implement-feature` section 7.
- Run a bounded `/microscope` pass over cd69d140..HEAD. That range covers the post-pass-13 integration commits audit 1 named, the fix commit's `page.html:11840-11857` change and the new marks-history.mjs rows. No pass has reviewed them, and precondition 1 needs the latest pass clean over what lands.
- The coordinator runs the feature profile at the completion tree, which closes SH3 and SH5, and records `/verify` there. `verify_ledger.py assert` has no record for tree 7e60e0e5.

Ledgers:
- `sprint_workflow.py record-review` for slice B pass 13 and the new pass, before `mark-feature F-284 --state completed`.
- `docs/sprints/CURRENT_SPRINT.md:18` reads `pending` and `BACKLOG.md:456` in progress. Both go to done.
- SPRINT_TRACKER `Days actual`, measured or `not measured`.
- CHANGELOG `## Unreleased` lines for the eraser, the sculptor and the Undo and Redo buttons and keys.

AS_BUILT fields, as audit 1 listed them, with these additions:
- Tests added: the completion rows `observeEtdrsLaterality`, `observeEntryKinds`, `observeHistoryGuards`, `observeLoadEntry`, `observeInflightReplies` and the AC1 restored-label check. The `/measure` hold route (`MEASURE_LATE_MS` 3000) is test-only.
- LLD updated: public-api.md (builder at `:349-382`, the signature block at `:426-465`) and feature-availability.md (`:227-234`).
- User-facing documentation: README.md, use.html, more.html and the page's tool sentence dict, plus whatever closes S1.
- Notes and open evidence: AC3's refused-change clause rests on the store unit rows and the refused sculpt rows, not on the near-nothing click. SH4's "More snapshot check" has no instrument in the tree, so the read is the evidence. AC6's figure is 58,131,048 bytes against a bound of 120,000,000. The merge-induced laterality defect was fixed in dd1f9a1a and pinned by the completion row, with N1's displayed-image gap. Eraser and sculptor have no key. A spline's curve may leave the image.
- Deviations from the design plan: the lead rulings through slice B pass 12 and the pass 1 to 2 retirements, as audit 1 listed. No AC clause was descoped.
- Follow-ups: F-292 and the F-264 dependency, as audit 1 listed.
