F-284 completion audit 1: 3 D defects, 2 S smells, 2 N nitpicks, 4 O open rows.

Audited tree: sprint/s49 at 5c569faf, tree 5c1863f8b050. Read only. Commands run: `python3 scripts/verify_ledger.py assert` (FAIL, no record for tree 5c1863f8b050), `python3 scripts/prose_check.py` (OK), `python3 scripts/deviation_check.py` (OK, 35 deviations), `python3 scripts/sprint_workflow.py status`, `npx eslint` on marks-history.mjs and page-volume.test.ts (exit 0), `npx vitest run` on page-volume.test.ts, mark-documents.test.ts, annotation-state.test.ts and sculpt.test.ts (4 files, 160 tests, pass). No browser suite and no viewer was started, so no viewer needed stopping.

Verdict: not completable. Precondition 6 fails on four open rows and one contradicted row, step 9 fails on two LLD files, and precondition 2 fails because no verify record exists at the current tree.

## Acceptance inventory

| Row | Declared evidence | Where in the tree | Disposition |
|-----|-------------------|-------------------|-------------|
| AC1 | Browser case, plus unit near function cases | `marks-history.mjs:365-497` (off-band 8 px press through onPointerDown, two marks in one click and one entry, the other image's probe kept, the band press through bindShape). Unit: `packages/core/src/sculpt.test.ts`, the near cases | Open, one clause. The row requires that one Ctrl+Z restores the rectangle "with its measured label". `marks-history.mjs:401-405` compares the restored points only, and no label or report is read after the undo. Everything else satisfied |
| AC2 | Browser case with aspect, labels and requests, plus unit push at minSpacing 1 | `marks-history.mjs:498-993` (internal push grows at :618, label is the new contour's area at :547-575, spline control points on the anisotropic synthetic with one request and its undo at :619-659, counter-clockwise and Flip H at :660-759, no mark within the radius at :760-803, save then push at :846-867, clamp at :868-993). Unit: `sculpt.test.ts:851` onward, the five hand-computed rings of the Tests row (20 hits on the row's sample values) | Satisfied |
| AC3 | Browser walk, guard cases, in-flight reply cases, folder open, key-image read after undo | `marks-history.mjs:2156-2278`: walk, two undos, one redo, draft and live drag guards, folder open reset. Recolour one entry at :2519-2547. Replacing load one entry at :2842-2917 | Open, several clauses with no observation: (a) the three in-flight `/measure` cases (undo while a reply is in flight, the draw, move, erase, undo, move case, and the move twice, erase, undo case with the fresh `nextNote` id). The AC5 pre-reply undo and redo at :2357-2366 asserts no label, so it does not stand in. (b) Undo of a Load marks keeps the key-image list (no key-image read in the suite). (c) One entry each for the Delete key, Remove, a text size change and spline control point add and delete (grep finds no Delete row and no control point row, and the text size row at :2371 draws at size rather than changing one). (d) Load marks over several images as one entry (the replacing load row covers one image). (e) The modal, note input and in-flight handle move guards (only the draft and the pan drag are observed) |
| AC4 | Browser case over 51 changes, unit cap | `marks-history.mjs:2279-2308`, `annotation-state.test.ts:517` and `:537` | Satisfied |
| AC5 | Browser kinds walk, unit builder and `recordGroupToMark` per kind | `marks-history.mjs:2309-2518` (kinds, save, undo, redo, load with no duplicate), ETDRS stored spacing at :2591-2726, two no-UID images at :2929-2972. Unit: `mark-documents.test.ts:1767` onward | Satisfied |
| AC6 | Scratch `node --expose-gc` harness, figure and margin in source and a permanent test | `packages/core/src/annotation-state.ts:16-25` records the workload, 58,131,048 bytes measured, 895,823,576 bytes for the deep-copy baseline, margin 2x, bound 120,000,000 bytes. `annotation-state.test.ts:576-598` pins the sharing the bound stands on | Satisfied. The measurement was run and recorded. The permanent test pins reachable record count, not heap bytes, which the plan permits |
| AC7 | Browser buttons on empty and non-empty stacks, press during draft and drag | `marks-history.mjs:2157-2190`, `:2242-2257`, `:2258-2278`, `observeBeforeOpen` at :2973-2988 | Satisfied |
| AC8 | Browser case with the build absent | `marks-history.mjs:2989-3029`, each of the four named sentences awaited and the notes count unchanged, the length measures | Satisfied |
| SH1 | Remote frame refusals | `marks-history.mjs:3030-3099`, F-202 has landed | Satisfied |
| SH2 | Grey bytes before and after, `requestAdapter` grep | `marks-history.mjs:347` canvas bytes, `:3100-3126` grep | Satisfied, as of pass 13's run at cd69d140 |
| SH3 | `bin/ocelli.sh gate viewer-browser`, exit code from the command | `bin/ocelli.sh:70` registers marks-history.mjs with F-284 | Open. Registration satisfied. The gate run at the final tree is a measurement nobody has recorded: pass 13 ran marks-history.mjs, marks.mjs and conformance.mjs alone at cd69d140, before the merge brought in F-283 and F-203 slice D, and `verify_ledger.py assert` has no record for tree 5c1863f8b050 |
| SH4 | More snapshot check and a read of README, Use and More | No More snapshot test exists (only `preview.rs:9068` serves more.html, the sentence pins at `preview.rs:350-355` cover the page's tool dict). The read finds D1 | Contradicted, see D1 |
| SH5 | Existing suites on the final tree | none recorded at the final tree | Open, same reason as SH3 |

## Defects

D1. `examples/folder-viewer/src/more.html:155`, the F-263 row, contradicts itself. The merge 9ef37554 kept the sprint side's "The slice intersection and overlay grid toggles, planar rotate and the placed lens are controls now" and then the F-284 side's tail "Rotation and the placed lens still need controls". The tail was written before F-283 landed, and 376d7bbd had already removed it. The product copy now says the placed lens both is and is not a control, which is SH4's "overstated row". Fix: drop "Rotation and the placed lens still need controls" from the row. Whatever still needs a control after F-283 goes in F-283's own words, not F-284's stale ones.

D2. `docs/lld/feature-availability.md:3` lacks F-284 in its F-IDs line, and the F-263 paragraph at `:211-225` carries no eraser, sculptor and undo availability sentence and no remote refusal. The plan's LLD impact (`F-284-design.md:1025-1026`) names this file and paragraph. Fix through `/implement-feature` and a fresh review, or at completion step 9: add F-284, bump Last updated, and state that the four controls are page JavaScript over held frames and SVG ink with the same answer on tiers A, B and C, unavailable by name without the built `packages/core/dist`, and refused by name on the remote frame.

D3. The record builder is described in no LLD file. The plan's LLD impact (`F-284-design.md:1023-1024`) says the F-263 paragraph area of `docs/lld/public-api.md` gains it. `git grep` over `docs/` finds none of `markToRecordGroup`, `marksToRecord`, `markToRecord`, `recordGroupToMark`, `groupTrackingUid` or `changedGroups` (`examples/folder-viewer/src/mark-documents.mjs:706-983`), nor the stored `ETDRS ROW SPACING` `99OCELLI` NUM. public-api.md's F-284 paragraphs at `:385-389` cover only the store, `markNearGeometry` and `sculptPush`. Fix: add the builder's contract (every kind's own path in drawn order and full doubles, no `mark.result`, the image reference left out without a SOP Instance UID, the tracking UID comparison) where the plan says.

## Smells

S1. The post-pass-13 integration commits carry a behaviour fix with no regression row and no review pass. Merging F-283 (9ef37554) turned F-284's rebuild call `etdrsLaterality()` into a call of F-283's `etdrsLaterality(vp)` with no argument, so `displayedImage(undefined)` gave null and a grid rebuilt by undo or redo lost its side quietly: the readout at `page.html:10594-10595` would then name neither nasal nor temporal on a lateral image. dd1f9a1a fixes it correctly (see the integration review below), but no browser or unit row places a grid on an L or R image, undoes a change and reads the side, so a revert stays green, against CLAUDE.md's "a new test would actually fail". The last clean microscope pass is pass 13 at cd69d140. 550e2dcf, the merge resolutions, dba18d74 and dd1f9a1a are coordinator changes after it, and precondition 1 needs the latest pass to cover what lands. Fix: a row in marks-history.mjs on an isotropic fixture with Image Laterality L that changes a grid's image, undoes and reads the readout's side, red with `imageForKey(key)` replaced by null, then a bounded microscope pass over cd69d140..5c569faf.

S2. The new public exports of `@ocelli/core` are in no user-facing document. `sculptPush`, `sculptExternal`, `markNearGeometry`, `putAnnotations`, `removeAnnotation`, `refreshAnnotations` and `ANNOTATION_HISTORY_CAP` appear nowhere in README.md, use.html or more.html. The Use book's store sample at `use.html:989-997` and More's "Save, load, undo" details at `more.html:635-648` list only the pre-F-284 calls, while `use.html:987` already describes the cap and the sharing. The plan's documentation impact (`F-284-design.md:1030-1043`) left these out, so the review never asked for them. Fix: extend the two samples with the batch put, the removal and the refresh, and name the near and push functions where the Use book describes the library's geometry.

## Nitpicks

N1. `examples/folder-viewer/src/page.html:11841` rebuilds a grid with `temporalIsPositiveX` false, while placement at `:10546` passes `laterality === "L"`. The result is the same because `packages/core/src/marks.ts:251-254` says the flag does not move the grid, but two call sites of one rule disagree. Pass `note.laterality === "L"` after computing it, or comment why false is safe.

N2. `README.md:751` came out of the merge as one overlong line ("Laterality, or else its Laterality, names one. The drag probe shows the column, row and modality value while"). Rewrap it with the paragraph.

## Documentation check (item 2)

- Tests table: all six rows have their artefacts. Fixtures in `sculpt.test.ts` carry the hand-computed rings, the store unit rows exist at `annotation-state.test.ts:170-598`, the builder fixtures in `mark-documents.test.ts`, the browser suite is `marks-history.mjs`, and SH5's regression row is open with SH3. The near and push fixtures are client-space geometry, and the plan's statement at `F-284-design.md:961-966` that no DICOM section applies is accurate. The builder's PS3.16 citations ride F-263's D6.
- LLD: public-api.md carries F-284 (`:3`) and describes the store, near and push (`:385-389`), but not the builder (D3). feature-availability.md fails (D2). geometry.md is correctly untouched.
- README.md:466 and `:752-772`, use.html:885 and `:987-988` describe the eraser (ten screen px, one undo step), the sculptor (cursor circle, no-op with no mark within it and the deliberate difference from 5.8.2, the clamp, the spline curve caveat the pass 3 ruling requires), Undo and Redo (buttons beside Save marks, Ctrl+Z and Ctrl+Shift+Z or Cmd on a Mac, fifty entries, disabled on an empty stack, folder open clears) and the built-package requirement. These agree with the page: `tool-eraser` and `tool-sculpt` at `page.html:956-957` have no key, the buttons at `:1108-1109` start disabled. more.html:155 describes the same but is contradicted by its own stale tail (D1).

## Integration commits (item 3)

- 550e2dcf. `stopViewer(server.child)` at `marks-history.mjs:3095` matches `stopViewer(child)` in `tools/bench/src/viewer_work.mjs:412`, fixing pass 13's leaked viewer. The comment rewrite at `page.html:4444-4453` applies pass 13 N1 and is true of the code pass 13 read. Not reviewed after the fact (S1).
- dba18d74. `page-volume.test.ts:342` and `:383` add `sculpt: null` to the two F-203 harness scopes because `onPointerDown` now reads the held sculpt. Correct and minimal, and the file passes.
- dd1f9a1a. `etdrsLaterality(vp)` is now `etdrsImageLaterality(displayedImage(vp))` at `page.html:10570-10579`, whose body is byte for byte F-283's body at 376d7bbd (`image && image.info ? image.info.laterality : ""`, then L or R or ""), so F-283's placement rule is exact. The rebuild at `:11852` reads `etdrsImageLaterality(imageForKey(key))` with `key` the record id passed from `rebuildNotes` at `:11886`. The record id is the `noteKey` the placement used (`:10552`), and `imageForKey` (`:11787-11793`) scans `allImages()` by that key, so the side comes from the grid's own image, not the displayed one. The `selected` global was dropped from the file's `/* global */` line because `eslint.config.js:718` now declares it, and eslint passes. The fix has no regression row (S1).
- 9ef37554 resolutions, against both parents:
  - bin/ocelli.sh:70: the union holds every file of both sides (marks-history.mjs from F-284, mpr.mjs from the sprint) and both IDs (F-284 and F-203). Nothing lost.
  - docs/lld/public-api.md:3: takes the sprint line, which already holds F-284 and adds F-202. Nothing lost.
  - README.md: the tool list keeps Eraser and Sculptor ("eight new controls") and the sprint's Rotate planar and Magnify lens. The ETDRS sentence keeps F-283's laterality clause and F-284's eraser to undo sentences. Nothing lost (N2 on wrapping).
  - more.html:155: the union loses nothing but keeps a stale F-284 sentence (D1).
  - page.html:16268-16273: keeps `syncHistoryButtons()` and the whole F-203 slice D block.
  - dicomweb.mjs:172-178: keeps both `server.closeAllConnections?.()` and the socket destroy loop over the `sockets` set declared at `:168`. Redundant but harmless.

## Deviations (item 4)

None needed. The HLD names none of the three controls (`F-284-design.md:20-107`), and every departure the rulings take is from cornerstone3D 5.8.2 rather than from the HLD, each stated with its measured reason under "What the specification does not cover" and the rulings: one erase gesture one undo step, per-push winding normalisation, closing-edge containment, the 1e-5 rad angle equality, a push leaving fewer than three points refused, a drag with no mark in the radius doing nothing, the extent clamp, and the minSpacing drop. `docs/hld/DEVIATIONS.md` has no F-284 row and `deviation_check.py` is clean. The AS_BUILT "Deviations" field is "none", and "Deviations from the design plan" must list those departures and the lead rulings through pass 12.

## What the completion entry must record (item 5)

Blockers first: fix D1 to D3 and S1 to S2 through `/implement-feature` and a fresh `/microscope` pass that covers cd69d140..HEAD, close AC1 and AC3's missing clauses with rows or with an approved scope change in the plan, then run `/verify` (`gate --sprint` per the end-of-sprint rule, which also closes SH3 and SH5) on the final staged tree.

Ledgers:
- `python3 scripts/sprint_workflow.py record-review` for slice B pass 13 and the new pass, because sprint state still shows `p4 0d/0s`, before `mark-feature F-284 --state completed`.
- `docs/sprints/CURRENT_SPRINT.md:18` says `pending` while `BACKLOG.md:456` and sprint state say in progress. Reconcile both to done.
- SPRINT_TRACKER row with `Days actual` measured or `not measured` (estimate 3w).
- CHANGELOG `## Unreleased` lines for the eraser, the sculptor and the undo and redo buttons, which are user-visible and absent today.

AS_BUILT fields, in the documented order:
- What was built: the store's structural sharing, freeze, cap of 50, `putAnnotations`, `removeAnnotation`, `refreshAnnotations`. `markNearGeometry`, `sculptPush`, `sculptExternal`, `SculptExtent`. The record builder and rebuild in mark-documents.mjs. The page's eraser, sculptor, Undo and Redo buttons and keys, the held sculpt's pointer choke point and hold class, and the module await before `beginOpen`.
- HLD sections implemented: decision D13, B-parity-surface.md:25 tool-class counts only.
- Deviations: none.
- Crates / packages modified: packages/core (annotation-state.ts, sculpt.ts, index.ts and their tests), examples/folder-viewer (page.html, mark-documents.mjs, tests and docs), bin/ocelli.sh, eslint.config.js.
- Tests added: sculpt.test.ts near and push fixtures, annotation-state.test.ts store rows, mark-documents.test.ts builder rows, marks-history.mjs, the reworked marks.mjs and conformance.mjs rows (retired observations named per the pass 2 ruling), preview.rs sentence pins at :350-355, the page-volume.test.ts stubs.
- Fixture provenance: client-space geometry hand-computed in the plan's Tests row, no DICOM section applies. The builder rows cite PS3.16 TID 1410 and TID 1501 through F-263. No pixel arithmetic.
- Verification: the final tree's profile record.
- Corpus: no corpus row, the suite runs on synthetic studies.
- Tier coverage: A, B and C full, page JavaScript over held frames and SVG ink, no adapter, SH2's grey bytes and grep.
- LLD updated: public-api.md and feature-availability.md, after D2 and D3.
- User-facing documentation: README.md, use.html, more.html and the page's tool sentence dict.
- Deviations from the design plan: the lead rulings from 2026-11-23 through the ruling after slice B pass 12, including the pass 1 to 2 retirement of the marks.mjs pending-saves and conformance.mjs aborted observations, and any AC3 or AC1 clause dropped by scope change.
- Notes for future sessions and open evidence: AC6's measured figure and margin (58,131,048 bytes, bound 120,000,000), any AC row left open, the merge-induced laterality defect and its fix in dd1f9a1a, that the eraser and sculptor still have no key, that a spline's evaluated curve may leave the image, the review count (design 6 passes, A1 4, A2a 4, A2b 5, B 13 plus any new pass), implemented by GLM with Claude reviewers and coordinator integration commits.

Follow-up stories: F-292 (`BACKLOG.md:461`, arrow labels through Save and Load marks, filed from slice B pass 2, depends on F-284). F-264 (`BACKLOG.md:454`) depends on F-284 and unblocks at completion. No other follow-up is filed. If AC3's missing clauses are descoped rather than tested, they need their own filed story.
