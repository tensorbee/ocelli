# F-284 design review, pass 3

Reviewed file: `.claude/plans/F-284-design.md` (1021 lines)
sha256: `4085b3cd99384a7a07951b520d21bb56da2e0ac4ffcee7b2ad7055ee71360f1d`
(`shasum -a 256 .claude/plans/F-284-design.md`)
Reviewer: independent adversarial design reviewer, read only
Date: 2026-11-24
Tree: `sprint/s49` at `7c458349`, clean
Judged against: `.claude/commands/design.md`, pass 1 and pass 2 in
`.claude/reviews/`, the tree, cornerstone3D 5.8.2 under
`tools/oracle/node_modules/@cornerstonejs` (both `package.json:3` read
`5.8.2`), decision D13 and CLAUDE.md. The lead rulings at plan lines 940-1021
are binding.

Citations re-checked and correct, not repeated below: `page.html` 851-872,
996, 998-999, 1024, 1130, 1180, 1225, 1288, 1292-1293, 1506, 1574,
1986-1990, 4311-4313, 5097, 5169, 5177, 5649-5652, 5665-5668, 8700,
8703-8704, 8994, 9019-9023, 9367, 9379, 9384, 9451, 9467-9477, 9645-9648,
9667, 9680-9681, 9685-9696, 9699, 10130-10152, 10170-10175, 10188, 10192,
10326, 10427-10434, 10536, 10569, 10577, 10583-10586 (hit stroke width 12 at
`:10400`, so 6 px each side, and the 8 px press is off the band), 10588-10593,
10621, 10796, 10917, 11041, 11065-11070, 11207-11208, 11221, 11259, 11262,
11267, 11275, 11305, 11307, 11331, 11384-11386, 11399-11404, 13373,
`annotation-state.ts` 58-94, 64-71, 67, 68, 80, 82-88, 93, 97-113, 103,
116-175, `annotation-state.test.ts` 61, 72, 81, 93, 108, `sr.ts` 108-127,
118, 150, 153, 202-206, `sculpt.ts` 1-7, 17-56, 62-96, `index.ts` 244-250,
`marks.ts` 41-43, `mark-documents.mjs` 19, 25-39, 149-151, 161-162,
164-171, 173-180, 202, 221-222, 234-235, 318-319, 357-363, 386-397,
538-539, 587, 597, `mark-documents.test.ts` 11-12, `sculpt.test.ts` 3,
`preview.rs` 339-348, `AnnotationEraserTool.js` 38, 46, 55,
`AnnotationTool.js` 299, `SculptorTool.js` 20-24, 107, 229-233, 310, 486,
`CircleSculptCursor.js` 25-26, 31-37, 39-40, `historyMemo/index.js` 8 and
125, `BaseTool.js` 236-241, F-263 plan 104-109, 137-139, 168-171, 200,
1756, `BACKLOG.md` 284, 293, 451-454, `AS_BUILT.md:6374`, `more.html:155`,
`use.html:977`, `public-api.md` 331, 371, 375,
`feature-availability.md:207-210`, `WORKFLOW.md:313`, `bin/ocelli.sh:70`,
HLD `11-decision-log.md:34`, `B-parity-surface.md` 20 and 25,
`22-testing-and-tolerance.md:22`, `DEVIATIONS.md:24`.

Template: every section of `.claude/commands/design.md`'s plan template is
present, all three tier rows are answered, no unmeasured number is written
(AC6 keeps its bound open by ruling 1), and D13 holds (the record is an SR
content tree validated by `contentTree`, no sidecar).

## Pass 2 disposition

| Pass 2 | Disposition | Evidence |
|--------|-------------|----------|
| P2-D1 eraser parity claim | Closed | Plan 847-850 now names `:46` and `AnnotationTool.js:299` as a departure. The same paragraph's sculptor clause is newly false, P3-D1 |
| P2-D2 off-band routing | Closed | Plan 209-217, 263-270, 739-741, AC1 fourth case, AC2 second case. `sed -n 9014,9023p page.html` shows `if (onMark && isDraw(tool)) return` at `:9016`, so an on-band press never reaches the new `onPointerDown` branch and no press is erased twice |
| P2-D3 push space and rule | Open | Space and unit closed at plan 245-252 and 509-514. The insertion rule misquotes the reference step and leaves the arc direction, the inside vertices and the edge angle undetermined, P3-D2 |
| P2-D4 record builder | Closed, new finding | Plan 381-410 and 706-713 give the builder its own path. The IMAGE omission covers only the instance UID, P3-D4 |
| P2-D5 spline type | Closed | Plan 299-302, 489-493, AC5. `grep -n splineScaleInput page.html` finds the Scale input that AC5's 0.7 sets, and `:9384` holds the scale in the token |
| P2-D6 absent build | Closed, new smell | AC8 and the state row at plan 571. The await position is unstated, P3-S1 |
| P2-D7 folder reset | Closed | Plan 356-361 and AC3's second-folder case. Line slips, P3-N1 |
| P2-D8 Save and report | Closed, new findings | `REPORT` UIDREF at plan 433-437 and AC5's save case. The refresh has no store operation, P3-D3, and the view and store points diverge, P3-S2 |
| P2-D9 batch removals | Closed | `putAnnotations(state, puts, removedIds)` at plan 517-522, AC3, Tests row 829 |
| P2-D10 revision source | Open | The counter is stated at plan 326-336 but the existing per-note increment it feeds can still collide, P3-D5 |
| P2-D11 names and call sites | Closed | `markImage` at `:11065`, `clientToImage` at `:9667`, `markStudyChanged` at `:11221`, each by `grep -nE "function (markImage|clientToImage|markStudyChanged)"` |
| P2-S1 rebuild granularity | Reopened as P3-D6 | Plan 316-323 states per-group identity, which `contentTree`'s copy makes impossible |
| P2-S2 rotation | Closed | Plan 217-224, 667-670, Tests row 827 |
| P2-S3 ETDRS rebuild | Closed, new findings | Plan 447-454. The spacing source is the displayed image's, P3-D7, and the laterality has no item, P3-N2 |
| P2-S4 Load non-mark state | Closed | Plan 337-343 and AC3's key-image read |
| P2-N1 AC7 guards | Closed | AC7 at plan 646 lists the in-flight move and drag |

## New findings

### P3-D1. Defect. The Parity section says the sculptor's insertion differs from the reference's 0.25 rad arc samples, which the plan now adopts

Plan lines 851-853.

Evidence: plan 851-853 reads "while the insertion floor deliberately differs
from the reference's 0.25 rad arc samples (`SculptorTool.js:229-233`)". The
body says the opposite. Scope 2 at plan 253-260 inserts "at an angular step of
0.25 rad, the reference's sample density", Approach 2 at plan 675-679 does the
same, and the pass 2 ruling at plan 1017-1019 and Deviations at plan 869-871
say "the reference's 0.25 rad sample step and the plan's own `minSpacing`
drop". This is the same false parity shape as pass 1 D1 and pass 2 P2-D1,
moved to the sculptor clause.

Fix: replace the clause with "the sculptor's cursor radius against
`CircleSculptCursor.js:25-26` and `:31-37` and its arc samples against
`SculptorTool.js:229-233`, with the `minSpacing = 1` drop a named addition the
reference never reads (`CircleSculptCursor.js:39-40`, `SculptorTool.js:310`
uncalled)".

### P3-D2. Defect. The push rule misquotes the reference step and leaves the ring it produces undetermined, so AC2 and the push fixture cannot be hand-computed

Plan lines 253-260, 673-679, AC2 at 641, Tests row 828. Continues P2-D3.

Evidence, from `sed -n 115,150p`, `sed -n 219,236p SculptorTool.js` and
`sed -n 50,77p SculptorTool/CircleSculptCursor.js`:
- The reference step is not 0.25 rad. It is `(ae - a0) / count` with
  `count = Math.ceil(Math.abs(a0 - ae) / 0.25)`, samples `i = 0..count`
  inclusive (`:229-232`), so the step is at most 0.25 and both ends are on the
  arc. The plan's "at an angular step of 0.25 rad" gives different points.
- The direction round the circle is chosen by `external` and `closed`
  (`:223-227`). Two arcs join an entry and an exit, and the plan says only
  "between the contour's entry point and its exit point".
- The entry and exit angles are `getEdge`'s direction to the midpoint of the
  crossing segment (`CircleSculptCursor.js:50-57`), not the true circle and
  segment intersection.
- The reference removes the vertices inside the circle and puts the arc
  samples in their place (`pushArr` up to the enter index, then the arc,
  `SculptorTool.js:126-133`). Approach 2 at plan 674-675 says the push "moves
  the ring's near vertices onto the cursor circle's edge" and also inserts
  samples, which is a different ring.

Hand recomputation, client px, circle centre (0, 0), radius 10, a closed ring
whose edge runs along y = 5 through (-20, 5), (0, 5) and (20, 5), cursor
outside the contour:
- Edge angles from the segment midpoints (-10, 5) and (10, 5): a0 =
  atan2(5, -10) = 2.677945 rad, a1 = atan2(5, 10) = 0.463648 rad. The edge
  point is (-8.9443, 4.4721), while the true intersection is (-8.6603, 5).
- External and closed takes `aeAlt` = 0.463648, so count = ceil(2.214297 /
  0.25) = 9 and step = -0.246033 rad. The ten samples are (-8.9443, 4.4721),
  (-7.5857, 6.5159), (-5.7703, 8.1673), (-3.6073, 9.3267), (-1.2271,
  9.9244), (1.2271, 9.9244), (3.6073, 9.3267), (5.7703, 8.1673), (7.5857,
  6.5159), (8.9443, 4.4721), and (0, 5) is removed.
- The other direction (`ae` = 6.746833) gives count 17, an arc under the
  centre and a different ring.
- The plan's literal 0.25 step gives (-7.5598, 6.5460) as the second sample
  and ends at (7.7886, 6.2719), short of the exit.
- Moving (0, 5) radially as Approach 2 says leaves (0, 10) between (-1.2271,
  9.9244) and (1.2271, 9.9244), 1.2299 px from each, so the `minSpacing = 1`
  drop keeps it and the ring has eleven points.

Four readings give four rings, so "hand-computed new points and insertions
under the stated rule" (plan 828) is not determined, and AC2's wrong
implementation "a push that inserts no points" is the only shape rejected.

Fix: state the rule as the reference's. The ring is walked, vertices with
distance less than the radius are removed, each in or out transition takes the
angle from the centre to the crossing segment's midpoint, the arc runs from a0
to ae with ae chosen as `SculptorTool.js:223-227` chooses it (state whether
the push is external, cursor outside the contour, or internal), the samples
are `a0 + i * (ae - a0) / count` for `i = 0..count` with `count =
ceil(|ae - a0| / 0.25)`, and then any point closer than `minSpacing` client px
to its predecessor is dropped (name which of the pair goes). Delete "moves the
ring's near vertices onto the cursor circle's edge" from Approach 2. Put the
worked example above in the fixture row with its ten points, and add to AC2's
wrong-implementation column "an arc taken the other way round the circle" and
"an exact 0.25 rad step".

### P3-D3. Defect. Save marks' non-history refresh has no store operation in the proposed surface

Plan lines 361-369, 433-437, 551, 573, 727-729, Proposed new public surface
496-525.

Evidence: `sed -n 58,94p annotation-state.ts`: `putAnnotation` always pushes
the prior list onto `undo` (`:92`) and clears `redo` (`:93`). The proposed
`removeAnnotation` and `putAnnotations` are history entries by plan 305-307
and 519-521. Plan 696-697 freezes stored records. So the only routes to "each
saved mark's record gains the `REPORT` UIDREF item ... with no history entry"
are a put, which pushes an entry and clears redo (against plan 573 and the
AC5 save, undo, redo case), or a write into a frozen record or into
`state.records`, which the freeze and `use.html:977` forbid. The plan names
the operation three times and never proposes it, and no Tests row covers it.

Fix: add a proposed function to the store surface, for example
`refreshAnnotations(state, puts)`, which replaces the named records in
`records` by id through the same `contentTree` validation and leaves `undo`
and `redo` untouched, with a unit row (depth unchanged, redo unchanged, a
refused tree returns null) and a line in the LLD impact for
`public-api.md:375`.

### P3-D4. Defect. The IMAGE omission covers only an empty SOP Instance UID, so an image without a SOP Class UID refuses every put

Plan lines 404-410, AC5 at 644.

Evidence:
- `sed -n 202,207p packages/core/src/sr.ts`: `contentTree` refuses an IMAGE
  item when `sopClass` or `sopInstance` is empty.
- `sed -n 11065,11070p page.html`: `markImage` passes `sopClass:
  info.sopClassUid || ""`.
- `sed -n 3873,3879p examples/folder-viewer/src/preview.rs`: `sopClassUid`
  comes from `optional_text(object, SOP_CLASS)` through `sendable_uid`,
  independently of `sopInstanceUid`, so an image can carry an instance UID
  and an empty class.

For such an image the builder writes the IMAGE child, `putAnnotation`
refuses the tree (`annotation-state.ts:67-71`), and by plan 370 "a refused
change pushes nothing", so every mark on that image is refused, where today
`addNote` draws it. AC5's no-UID case has neither UID and passes on the wrong
implementation.

Fix: omit the IMAGE child when either `sopClass` or `sopInstance` is empty,
citing `sr.ts:203-206`, and add to AC5 a mark on an image with a SOP Instance
UID and no SOP Class UID, wrong implementation "an image with one UID refused".

### P3-D5. Defect. The page-wide counter feeds the existing per-note increment, so a stale reply can still match a rebuilt note

Plan lines 326-336, state row 570, Ownership row 589, AC3 at 642, ruling at
1012-1013.

Evidence: `sed -n 10170,10176p page.html`: `remeasure` sets
`note.revision = (note.revision || 0) + 1`, per note, and the reply gate at
`:10188` and `:10192` matches the note id and that revision. The plan gives
the rebuilt note "its revision from a page-wide monotonic counter" and then
re-measures "through the existing `remeasure`", and does not say whether a
rebuilt note keeps its id or takes a fresh one from `nextNote`. With the id
kept and a counter that only rebuilds draw from:
- draw a length, revision 1, move it, revision 2 in flight, move it again,
  revision 3 in flight, erase, undo,
- the rebuilt note takes counter value 1 and `remeasure` makes it 2,
- the rebuilt note's own reply lands first and is correct, then the stale
  revision 2 reply for the first moved shape lands, matches id and revision,
  and stays as the label permanently.

That is a quietly wrong measurement. AC3's case (one move, erase, undo, move
again) passes on this implementation, because the colliding reply there
belongs to the shape the undo restores.

Fix: state one of the two rules in Scope 3. Either every revision on the page
comes from the counter, `remeasure`'s increment at `:10172` included (for
example `note.revision = ++revisionCounter`), or a rebuilt note takes a fresh
id from `nextNote` with `selected` remapped through its tracking UID. Add the
two-move case above to AC3 with the stale reply held until after the restored
note's reply, wrong implementation "a counter seeded rebuild that the per-note
increment can collide with".

### P3-D6. Defect. Per-mark group identity cannot survive a put, so the partial rebuild AC2 requires has no mechanism

Plan lines 316-323, 550, 574, AC2 at 641.

Evidence: plan 690-691 keeps "the one `contentTree` validation copy of the
incoming tree (`:67`), which becomes the stored record". `sed -n 145,255p
packages/core/src/sr.ts`: `copyItem` builds a new object for every node, the
CONTAINER branch at `:166` included, so after any put every per-mark group in
that image's record is a new object. Undo and redo swap to a record list built
by an earlier put, whose groups are again different objects. So "replaces only
the notes whose record or per-mark group changed by identity" degenerates to
the record level, every mark on the changed image is rebuilt and re-measured,
and AC2's "the other marks on the image keep their labels with no new
`/measure` request" fails on the plan's own design. The wrong implementation
AC2 names, "a rebuild that re-measures every mark on the image", is the one the
plan specifies.

Fix: name the per-mark comparison that survives the copy. For example, match a
group to its note by the tracking UID (`mark-documents.mjs:361-363`, kept on
every note from `page.html:10138`) and rebuild a note only when its group
differs structurally from the group the page last built for that tracking UID,
for puts, undo and redo alike, with a unit row on that comparison and AC2's
other-marks case extended to an undo of the push.

### P3-D7. Defect. The ETDRS rebuild reads the displayed image's spacing, so an undo with another image displayed draws the grid at the wrong scale

Plan lines 445-454. This is the lifecycle combination neither earlier pass
used: undo while a different image is displayed.

Evidence: plan 449-451 takes "the image's calibration row spacing
(`facts.calibrationRow`, `page.html:9451`)". `sed -n 9448,9451p page.html`:
`facts` is `vp.shownFacts`, the facts of the image the viewport shows, not of
the record's image. The note draws from its stored `marks` (`:9476`), which
nothing recomputes on display. Sequence: place an ETDRS grid on image A with
row spacing s, erase it, show image B of another series with spacing t, press
Ctrl+Z. The rebuild for A calls `core.etdrsMarks` with t, and the rings on A
come back scaled by s / t with no refusal, or are refused as
`ETDRS_UNCALIBRATED` when B has no spacing. AC5 walks every kind with the
marks' own image displayed, so it passes on this implementation.

Fix: either carry the placement's row spacing in the record as a `99OCELLI`
NUM (`ETDRS ROW SPACING`, unit `mm`) and rebuild from it, or resolve the
record's own image through the `noteKey` index (plan 322-323) and read that
image's calibration facts, refusing with the named sentence when they are not
held. Add to AC5 an ETDRS undo while an image of a different spacing is
displayed, reading the rebuilt rings against the placement's, wrong
implementation "the displayed image's spacing used for another image's grid".

### P3-S1. Smell. The await position at folder open is unstated, which leaves a mixed state where an undo removes a mark that was never in history

Plan lines 343-351, 571, 591, 729-731, AC8 at 647.

Evidence: plan 729-731 says `readFolder` "awaits both modules once" but not
where. `sed -n 5169,5196p page.html`: images begin to display after
`beginOpen(files)` at `:5195`. If the await resolves after the first image is
shown, a mark drawn in that window is in `notes` and not in the store. The
next put on that image writes the whole record from the notes (plan 294-295),
so it folds the earlier mark in, and an undo of that put drops both marks. AC8
asserts "A commit made before both modules resolve is not in history" with no
observation for it, and tests only the absent build.

Fix: await both modules before `beginOpen` (`page.html:5195`), with the
existing generation check after the await, so no commit precedes resolution
while the build is present, and reduce AC8's sentence to the absent-build case
it observes.

### P3-S2. Smell. After a save the view holds `fround` points and the store holds doubles, and the next put settles it silently

Plan lines 364-366, 551, 573.

Evidence: `sed -n 11202,11209p page.html` writes `froundPoints` into every
saved note. Plan 551 keeps "the store's drawn points staying full doubles".
The record builder writes "the drawn points" from the note (plan 381-385,
455-457), so the next put on that image writes the `fround` values into the
store, against plan 551, while an undo past the save restores doubles. Which
values a later undo restores then depends on whether another mark on the same
image was edited after the save.

Fix: choose one. Either the refresh of P3-D3 writes the same `fround` points
into the current record so view and store agree, and plan 551 says so, or the
save stops writing `froundPoints` into the notes, since `fround` is idempotent
and a second save writes the same numbers from the doubles (the reason given
at `page.html:11200-11201`).

### P3-N1. Nitpick. Five line citations are off by one to four

- `notes.clear()` is `page.html:5176`, not `:5175` (plan 358, 590, 731, 572).
- The "starts afresh" comment is `:5171`, not `:5173` (plan 359).
- `loadMarksModule` is defined at `:11049`, not `:11048` (plan 345, 591, 647,
  730).
- Delete's `cancelVideoMeasurement` call is `:10803`, not `:10801` (plan
  332, AC3).
- "What tier C claims" is `docs/hld/DEVIATIONS.md:98`, not `:94` (plan 45).

Each by `grep -n` on the quoted text.

### P3-N2. Nitpick. The ETDRS rebuild names a "stored laterality" no record item carries

Plan line 451. The `99OCELLI` list at plan 414-454 has no laterality item.
`sed -n 9483,9485p page.html`: `etdrsLaterality` returns `""` today, so
nothing is lost now. Say the rebuild recomputes laterality through
`etdrsLaterality`, or add a `LATERALITY` item.

## Counts and verdict

Defects 7, smells 2, nits 2.

Pass 2: 13 closed (P2-D1, D2, D4, D5, D6, D7, D8, D9, D11, S2, S3, S4, N1,
with D1, D4, D6, D8 and S3 spawning new findings), 2 open (P2-D3 as P3-D2,
P2-D10 as P3-D5), 1 reopened as a new defect (P2-S1 as P3-D6).

Verdict: not ready. The sculptor's ring cannot be hand-computed from the plan
(P3-D2), the revision rule still admits a stale reply that stays on a restored
mark (P3-D5), the partial rebuild AC2 relies on has no mechanism (P3-D6), the
ETDRS rebuild scales a grid by the wrong image (P3-D7), an image without a SOP
Class UID loses every mark (P3-D4), the Save refresh has no store operation
(P3-D3), and the Parity section contradicts the body (P3-D1).
