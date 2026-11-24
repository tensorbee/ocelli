# F-284 design review, pass 1

Reviewed file: `.claude/plans/F-284-design.md` (642 lines)
sha256: `378d06352595768cac71544a4a81b861cff38f1cb5290f69bc10650ff5bc7d02`
Reviewer: independent adversarial design reviewer, read only
Date: 2026-11-23
Judged against: `.claude/commands/design.md`, the F-263 extract
`.claude/scratch/S49-design-extracts/F-284-from-F-263.md`, the tree on
`sprint/s49`, cornerstone3D 5.8.2 under `tools/oracle/node_modules`, and
CLAUDE.md and AGENTS.md. The lead rulings of 2026-11-23 at plan lines 619-642
are treated as settled and binding.

Citations that checked out and are not repeated below: D13 at
`11-decision-log.md:34`, parity surface lines 20 and 25, both package.json
versions 5.8.2, D-07 at `DEVIATIONS.md:24` and `:94`, `public-api.md:371` and
`:375`, `use.html:977`, `feature-availability.md:207-210`,
`AnnotationEraserTool.js:38` and `:46`, `SculptorTool.js:20`,
`historyMemo/index.js:8` and `:125`, `BaseTool.js:236-241`, `page.html`
lines 1506, 1574, 1986-1990, 4311-4313, 5097, 5665-5668, 7615 (the only grep
hit), 9685-9696, 9699, 10130, 10170, 10326, 10796, 11041, 11331,
11384-11386, 11399-11404, 13373, `index.ts:244-250`,
`annotation-state.ts:58-94`, `:64-71`, `:93`, `:97-113`, `:116-175`,
`sculpt.ts:1-7`, `:17-56`, `:62-96`, `marks.ts:41-43`,
`mark-documents.mjs:19`, `:357`, `:587`, `:840`, `:871`, `:975`,
`mark-documents.test.ts:11-12`, `sculpt.test.ts:3`, `preview.rs:339-348`,
`bin/ocelli.sh:70`, `22-testing-and-tolerance.md:22`, `more.html:155`,
`AS_BUILT.md:6374`, F-263 plan lines 104-109, 137-139, 168-171 and 200.
`grep -c requestAdapter page.html` is 0 today.

## Findings

### D1. Defect. The eraser's "one undo step" is presented as reference parity, and 5.8.2 does the opposite

Plan lines 66-71, 133-134, 162-163, 534-536.

Evidence:
- `sed -n 37,50p tools/dist/esm/tools/AnnotationEraserTool.js` shows a loop
  that calls `AnnotationTool.createAnnotationMemo(element, annotation, {
  deleting: true })` once per removed annotation, with no
  `startGroupRecording` around it.
- `sed -n 243,300p tools/dist/esm/tools/base/AnnotationTool.js` shows
  `createAnnotationMemo` ending in `DefaultHistoryMemo.push(annotationMemo)`
  at line 299.
- `sed -n 112,131p core/dist/esm/utilities/historyMemo/index.js`: each
  ungrouped `push` advances `position` and `undoAvailable` by one.
- `grep -rn startGroupRecording tools/dist/esm core/dist/esm` finds the eraser
  nowhere.

So in cornerstone 5.8.2 one eraser click that removes two annotations makes
two undo steps. The plan's "removed in one undo step" (carried from the
extract, which is fine) is a departure, but the Parity section at line 535-536
claims to establish "per-annotation deleting memo behaviour against
`AnnotationEraserTool.js:38` and `:46`", which is a false parity claim.

Fix: keep the carried one-step wording, and add a bullet under "What the
specification does not cover" that names the departure with its evidence
(5.8.2 pushes one memo per annotation, `AnnotationTool.js:299`, ungrouped)
and the reason one step is better for the showcase. Rewrite the Parity
sentence to say the 10 px proximity matches `:38` and the history grouping
deliberately differs from `:46`.

### D2. Defect. The sculptor's "minSpacing = 1 push, the reference's push" misreads 5.8.2

Plan lines 72-74, 98-100, 176-178, 401-404, 536-537.

Evidence:
- `grep -rn "interpolatePointsWithinMaxSpacing\|maxSpacing" tools/dist/esm`
  returns only `SculptorTool.js:107` (stored into `sculptData`), `:310` (the
  definition) and `:318` (its body). The helper has no caller, so in 5.8.2
  `minSpacing` only feeds `getMaxSpacing`
  (`SculptorTool/CircleSculptCursor.js:39-40`,
  `Math.max(this.toolInfo.toolSize / 4, minSpacing)`) and that value is never
  read.
- `sed -n 212,234p tools/dist/esm/tools/SculptorTool.js`: inserted points are
  arc samples on the cursor circle at an angular step of 0.25 rad,
  `count = Math.ceil(Math.abs(a0 - ae) / 0.25)`.
- `sed -n 18,37p CircleSculptCursor.js`: the cursor radius is
  `min(clientWidth, clientHeight) / 24`, shrunk dynamically to the distance
  from the pointer to the contour.
- `sed -n 18,28p SculptorTool.js`: `referencedToolNames` is
  `PlanarFreehandROI` and `PlanarFreehandContourSegmentationTool` only, so the
  reference sculpts no spline and no livewire.

The plan never states the cursor radius, so AC2's "moves to the cursor
circle's edge" has no hand-computable expected value, and the parity claim
"the sculptor's `minSpacing = 1` push against `SculptorTool.js:20`" is not
what the reference does.

Fix: keep the carried `minSpacing = 1` floor as the plan's own decision under
"What the specification does not cover", record the reference's real rule
(0.25 rad arc steps at `SculptorTool.js:229-233`, radius at
`CircleSculptCursor.js:24-37`, `minSpacing` unused because
`interpolatePointsWithinMaxSpacing` has no caller), state the cursor radius
default and its unit, name that sculpting spline and livewire goes past the
reference's `referencedToolNames`, and correct the Parity sentence.

### D3. Defect. The store cannot express erase, Delete, Remove, a multi-mark erase or Load marks as "exactly one put", and the plan contradicts itself on what a record is

Plan lines 183-197 (Scope 3, "rebuilds that image's record with one
`putAnnotation`"), 208-211 (Scope 4, "Each mark's record tree is the TID 1410
or TID 1501 group"), 279-281, 305, 321.

Evidence:
- `sed -n 244,250p packages/core/src/index.ts` exports only
  `annotationsForFrame`, `createAnnotationState`, `putAnnotation`,
  `redoAnnotation` and `undoAnnotation`. There is no remove and no batch.
- `sed -n 53,94p packages/core/src/annotation-state.ts`: a put appends or
  replaces one id and pushes exactly one undo step.

If a record is one mark (Scope 4), Delete, Remove and erase have no store
operation at all, and an erase of two marks or a Load marks over several
marks needs several puts, which is several undo steps. If a record is one
image (Scope 3), its tree is not "the group", it is a CONTAINER root holding
the groups as CONTAINS children (`sr.ts:150-153` requires a null relationship
on the root and a relationship on every child), and a Load marks document
that places marks on several images is still several puts. The proposed
public surface (lines 271-284) adds only the cap.

Fix: pick one model and write it in Scope 3 and 4, the consumer map and the
state table. Either one record per image (id from the ruling 2 key, tree a
CONTAINER root whose CONTAINS children are the per-mark groups), or one
record per mark plus a proposed `removeAnnotation` and a single-step batch
put in `annotation-state.ts`. Either way, state how Load marks over several
images makes one entry, and add that to AC3.

### D4. Defect. Reusing `markToGroup` cannot build the record for several kinds and for an image without a SOP Instance UID

Plan lines 208-211, 227-237, 305, 423-426, and AC5 at line 381.

Evidence:
- `sed -n 25,40p mark-documents.mjs`: `SAVED_KINDS` has no `angle`, no
  `etdrs` and no `dragprobe`. `sed -n 358p mark-documents.mjs`:
  `if (!SAVED_KINDS.includes(mark.type)) return null`.
- `sed -n 385,402p mark-documents.mjs`: the bidirectional returns null unless
  the `/measure` reply has patient mm axes, so its record is refused before
  the reply lands and on any uncalibrated image. The circle and length groups
  also change shape with `mark.result`.
- `sed -n 202,212p mark-documents.mjs` and `sed -n 11065,11071p page.html`:
  `imageItem` writes `sopInstance: info.sopInstanceUid || ""`, and
  `sed -n 202,207p packages/core/src/sr.ts` refuses an IMAGE item whose
  `sopInstance` is empty. So every record for a mark on an image with no SOP
  Instance UID is refused by `contentTree` inside `putAnnotation`, which AC5
  says must never happen.

The plan says the record builder "reuses `markToGroup` for the standard group
and appends the `99OCELLI` items", which yields null for angle, ETDRS, a
withheld bidirectional and the no-UID image. The page then cannot record
those changes, and per line 206 "a refused change pushes nothing", so the
history silently skips them.

Fix: state that the record builder has its own group path for the kinds
`markToGroup` refuses (angle, ETDRS, any withheld bidirectional or circle),
that it omits the SELECTED_FROM IMAGE child, or never asks `imageItem` for
one, when the image has no SOP Instance UID, and that the record shape does
not depend on the `/measure` reply. Add a unit row per kind and add the
pre-reply bidirectional and the no-UID image to AC5's wrong-implementation
column.

### D5. Defect. The page's angle has three points, not four, and "until OQ1 answers" points at the wrong question

Plan line 227-228.

Evidence:
- `sed -n 9293,9298p page.html`: after the first arm the draft holds two
  points and `draft.points[2] = points[1]`. `sed -n 9095,9098p` sets
  `draft.points[2]` on move. `sed -n 10536p`: the label sits at the vertex
  `points[1]`. `addNote({ type: "angle", points, ... })` at `:9648` stores
  three points.
- This plan's OQ1 (line 578) is AC6's bound. The angle question is F-263's
  OQ1, the plain angle code, `grep -n "plain angle's measurement code"
  .claude/plans/F-263-design.md` gives line 1756.

Fix: "for an angle, the three points (first arm end, vertex, second arm end)
as the group's own POLYLINE graphic until F-263's OQ1 (the plain angle code,
`.claude/plans/F-263-design.md:1756`) is answered". Name the correction from
the extract's "four arm points" as re-measured.

### D6. Defect. The plan body was not reconciled with the four binding lead rulings

Plan lines 619-623 say the rulings exist "so the implementation and the
review read one answer". The body still gives the old answers.

Evidence, by ruling:
- Ruling 1 (bound fixed before the review loop closes, recorded in source and
  a permanent test). Lines 114-117, 363-365, 382 ("with the margin fixed
  before approval", "bound fixed from the measurement before approval"),
  480-483 and 584-587 still say before approval, and AC6's observation names
  only the scratch harness, not the permanent test.
- Ruling 2 (per-image key through `noteKey` kept for grouping, UID stays the
  stored frame of reference). Lines 186-192 still say `annotationsForFrame`
  "groups by the same key", the consumer map row at line 307 still makes
  `annotationsForFrame` the per-image provider with "Same key resolution as
  the put", and line 329 keys the record by `noteKey` only when there is no
  UID. `sed -n 96,113p annotation-state.ts` matches on `frameOfReference`
  exactly, so with the UID stored, `annotationsForFrame` returns every image
  that shares the UID, which is the grouping ruling 2 excludes.
- Ruling 3 (no flat points). AC6 at line 382 silently drops "and flat points"
  from P3-AC6 (extract line 134) while line 369-370 says the row is carried
  "minus the number it never had", so the change of meaning is not named.
- Ruling 4 (on-screen undo and redo buttons, disabled on an empty stack).
  No button id, no sentence entry, no `preview.rs` pin, no remote refusal and
  no acceptance row exists for them anywhere in Scope, the AC table, Tests or
  the documentation impact.

Fix: edit each cited line to the ruled answer. Give the per-image lookup a
named provider (the record id or a page index keyed by `noteKey`, not
`annotationsForFrame`). Say AC6 drops flat points by ruling 3. Add the two
button ids, their `SENTENCE` entries, their `#remote-state` refusal, and an
AC row: each button is disabled when its stack is empty, enabled after a put
or an undo, and does nothing while a draft, modal or note input is open,
with the wrong implementation "a button that stays enabled on an empty
stack" or "a button that undoes into an open draft".

### D7. Defect. "The sampled ring the page already draws" does not exist for circle and ellipse

Plan lines 166-169 and 397-398.

Evidence: `sed -n 10426,10434p page.html` (`shapeTag`): contour, spline and
livewire draw a `polygon`, the circle draws an SVG `ellipse`, the ellipse
draws an SVG `ellipse`. There is no sampled ring for either. The near list
also names no answer for angle, Cobb, height or ETDRS, all of which are DRAW
kinds at `page.html:1130`.

Fix: state that circle and ellipse use the analytic distance to the ellipse
outline in client space, or a ring the near function samples with a stated
count, with the fixture hand-computing one case. Give angle (two segments),
Cobb (two segments), height (one segment) and ETDRS (the outer circle, or
"not erasable" with a named sentence) an explicit answer.

### D8. Defect. A stale `/measure` reply survives an undo, because the rebuilt note's revision restarts

Plan line 340 ("A stale reply is dropped by the revision rule") and Scope 3
line 203-206.

Evidence: `sed -n 10170,10176p page.html`: `remeasure` sets
`note.revision = (note.revision || 0) + 1`. `sed -n 10188p page.html`: a
reply is kept while a note with the same id and `revision` exists. The
revision lives on the note object, not in the tree. A note rebuilt from its
tree by undo starts with no revision, so its first `remeasure` takes revision
1, which equals the revision of an older in-flight reply for the same id, and
that reply then writes the old shape's numbers onto the restored mark.

Fix: say the rebuild carries the revision forward (a page-wide monotonic
counter, or the replaced note's revision plus one), and add an AC3 case: an
undo while a reply is in flight drops the late reply and the restored mark
shows its own measurement, with the wrong implementation "revision reset on
rebuild".

### D9. Defect. The carrier of the marks is ambiguous, and the render-loop claim depends on the wrong reading

Plan lines 203-206 (undo "rebuild the notes from the trees"), 307, 431-434
("One `AnnotationState` replaces the `notes` Map as the carrier"), 494-497
("Render-loop allocation: none new").

Evidence: `sed -n 96,113p annotation-state.ts`: `annotationsForFrame` deep
copies each matching record through `contentTree` on every call
(`copyRecord` at `:106`). `sed -n 10569,10573p page.html` shows ink paths
reading `notes.get(noteKey(...))` during redraw. If drawing reads the store as
the consumer map row says, each redraw deep-copies every 4000-point ring and
re-runs `groupToMark`, which is new per-redraw allocation the Boundary row
denies. If the `notes` Map stays as a derived view, Approach 5 is wrong.

Fix: state that `notes` stays as the derived view the ink reads, rebuilt only
on a put, undo or redo, and that the store is read only on those commits.
Remove `annotationsForFrame` from the drawing row, or state its per-call copy
as the allocation it is.

### D10. Defect. Stale or wrong citations

Evidence, each by `sed -n` or `grep -n` on the cited file:
- Line 71: Eraser `toolName` is at `AnnotationEraserTool.js:55`, not `:54`
  (`:54` is the closing brace).
- Line 74: `SculptorTool.toolName` is at `SculptorTool.js:486`, not `:487`
  (`:487` is `export default`).
- Lines 121 and 604: the width check is `sr.ts:118`
  (`if (point.length !== width)`), not `:119`.
- Lines 382 and 516: the five tests in `annotation-state.test.ts` span 60 to
  126, the fifth starting at `:108`, not 60 to 115.
- Line 572: the `SENTENCE` dict opens at `page.html:1225` and its tool
  entries run 1231 to 1246 (`tool-dragprobe` at 1246), not 1231 to 1240.
- Line 608: `use.html:962` is the D13 sentence, not `contentTree`'s input
  contract.
- Line 449: F-263 "done" is cited to `BACKLOG.md:454`, which is F-284 itself,
  pending. F-263 is `BACKLOG.md:451`.
- Lines 14-16: "before F-263 phase 1 and phase 2 landed" is false. Phase 2 is
  F-283, pending (`BACKLOG.md:453`, `CURRENT_SPRINT.md:17`).
- Line 189: `fileIdentity` is `page.html:5649-5652`, `:5653` is blank.

Fix: replace each with the measured number or wording above.

### S1. Smell. The eraser rows do not reject the behaviours that distinguish it

Plan lines 162-170 and AC1 at line 377.

Evidence: AC1 erases one mark only, so an implementation that pushes one
entry per removed mark (the reference's behaviour, D1) passes it. "A mark
that was not visible is not erased" (line 169) has no row. The radius unit is
"10 canvas pixels" at line 163 and "10 client px" at lines 134 and 377, and
the page has a device pixel ratio, so the two differ.

Fix: one unit, client CSS px, everywhere. Add to AC1 a case with two marks
within 10 px removed by one click and restored by one Ctrl+Z, and a case
with a mark on another image or frame that is not erased.

### S2. Smell. As DRAW kinds, a press on a mark's hit band goes to the mark's own move, not to the eraser or sculptor

Plan lines 162 and 174 ("a `DRAW` kind") and Approach 5.

Evidence: `sed -n 9015,9016p page.html`: `if (onMark && isDraw(tool))
return`, so the viewport handler leaves a press on a mark to the mark.
`sed -n 10577,10633p page.html` (`bindShape`): for any DRAW tool the press
selects the note and starts a handle `move`. A press within 10 px of a line
is usually on its hit band, so the eraser would move the mark instead.

Fix: name the branch: `bindShape`'s pointerdown hands an eraser press to the
erase path and a sculptor press to the push before the select-and-move, and
AC1 and AC2 press on the hit band itself.

### S3. Smell. What the sculptor pushes on a spline, and in which space, is unstated

Plan line 174-182 and Approach 2.

Evidence: `sed -n 9367p page.html`: a spline note's `points` are its control
points, and the drawn ring is derived. `sed -n 154,161p mark-documents.mjs`
comment: the save writes the evaluated ring. The plan's near test works in
client space through `imageToClient`, while mark points are image space, and
a client-space circle is an ellipse in image space under aspect, zoom or
rotation.

Fix: state whether a spline push moves control points or converts the spline
to a freeform ring (and what the record's `SPLINE CONTROL POINTS` then
holds), and state that the push converts the cursor circle through
`imageToClient` and its inverse, with a fixture on a non-square aspect.

### S4. Smell. Competing mutation routes and lifecycle cases are missing

Plan lines 193-207 and the state table at 319-329.

Evidence: the guard at `page.html:11384` covers a modal, a draft and a note
input, not an in-flight `move` or `drag` (`sed -n 10622,10633p`), so Ctrl+Z
during a handle drag rebuilds notes under a live `move.id`. The ruled buttons
are not behind that guard at all. The enumerated puts omit text size
(`page.html:10917`), text edit, spline control point add and delete and the
spline type change, which AC5 itself exercises. `markStudyChanged`
(`page.html:10136`) is not named for undo and redo.

Fix: add state rows for undo during a move or drag (refused, or the drag is
cancelled first), for the buttons during a draft, and list every mutation
site that makes a put. Say undo and redo mark the study changed.

### S5. Smell. "Nothing lost" in AC5 is false at f32

Plan line 381 and Scope 4.

Evidence: `sed -n 140,152p mark-documents.mjs`: `pair()` applies `fround`
to every point `markToGroup` writes. Reusing it, the undo record restores
f32-rounded geometry, so a restored handle is not the drawn one.

Fix: either the record builder writes full double points, or AC5 states
equality after `fround` and its wrong-implementation column names "a
geometry that differs from the f32 rounding of the drawn points".

### S6. Smell. "Mutable alias" is rejected by AC6 and nothing observes it

Plan lines 382 and 413-416.

Evidence: today every put, undo and redo deep-copies (`annotation-state.ts:68`,
`:80`, `:82-88`), which is what protects history from a caller that mutates a
returned record. With identity sharing, `state.records[i].tree` is the same
object as the one in every undo step.

Fix: freeze stored records (or their trees) and add a unit case that writes
to a returned record and shows undo still restores the original, or that the
write throws.

### S7. Smell. Geometry in TypeScript needs its justification written

Plan lines 170-173, 271-278 and 521-526.

Evidence: `.claude/WORKFLOW.md:313` places geometry fixtures under
`crates/<crate>/tests/`, and the review brief's rule keeps geometry arithmetic
in Rust. `grep -rn "pub fn .*\(sculpt\|erase\|distance_to\)" crates/*/src`
finds no Rust equivalent, and F-093 already placed `sculptVertex` and
`eraseNearest` in `packages/core` (`BACKLOG.md:284`).

Fix: one sentence under "What the specification does not cover": the near
test and the push are interaction geometry beside F-093's functions, no Rust
provider exists, and the area of a pushed contour is still computed once in
Rust through `remeasure`.

### N1. Nitpick. Tier rows describe the wrong process

Plan lines 499-507. The new controls are page JavaScript (`page.html` is not
TypeScript) and run in the browser, the native process only measures. Say so
in tier A, B and C.

### N2. Nitpick. The `KIND` CODE item duplicates the tracking text

`sed -n 360p mark-documents.mjs` writes `TRACKING_PREFIX + mark.type` and
`sed -n 596,597p` already reads the kind from it. The carried `KIND` item can
stay, but the plan should say which wins when they disagree.

### N3. Nitpick. SH4 dropped "three documents"

Plan line 386 says "a read of the documents" where SH-AC4 (extract line 143)
says "the three documents". Restore the count or name README, Use and More.

### N4. Nitpick. Ctrl versus Cmd on macOS

`sed -n 10592p page.html` shows the page already treats Ctrl differently on
macOS (`MAC_PLATFORM`). The plan binds Ctrl+Z and Cmd+Z on every platform
without saying whether that is intended.

## Counts and verdict

Defects 10, smells 7, nits 4.

Verdict: not ready. The store model (D3), the record builder (D4) and the
unreconciled rulings (D6) must be settled before an implementer can follow
the plan, and the two parity claims (D1, D2) must be corrected so the plan
does not state cornerstone behaviour 5.8.2 does not have.
