# F-284 design review, pass 2

Reviewed file: `.claude/plans/F-284-design.md` (848 lines)
sha256: `a04e3ab87f725145047375594b580da798125d8732d96eea85d5b073c2e18783`
Reviewer: independent adversarial design reviewer, read only
Date: 2026-11-24
Judged against: `.claude/commands/design.md`, pass 1
(`.claude/reviews/F-284-design-pass-1.md`), the extract
`.claude/scratch/S49-design-extracts/F-284-from-F-263.md`, the tree on
`sprint/s49`, cornerstone3D 5.8.2 under `tools/oracle/node_modules`, and
CLAUDE.md. The lead rulings at plan lines 789-848 are binding.

Citations that checked out and are not repeated below:
`AnnotationEraserTool.js:38`, `:46`, `:55`, `AnnotationTool.js:299`,
`SculptorTool.js:20-24`, `:107`, `:229-233`, `:310`, `:486`,
`CircleSculptCursor.js:25-26`, `:31-37`, `:39-40`, `historyMemo/index.js:8`
and `:125`, `page.html` lines 851-872, 996, 998-999, 1024, 1130, 1180,
1225-1246, 1506, 1574, 1986-1990, 4311-4313, 5097, 5649-5652, 5665-5668,
7615, 9367, 9645-9648, 9685-9696, 9699, 10130, 10170, 10172, 10188, 10192,
10326, 10427-10434, 10536, 10569, 10577, 10588-10593, 10621, 10796, 10917,
11041, 11331, 11384-11386, 11399-11404, 13373, `annotation-state.ts:58-94`,
`:64-71`, `:67`, `:68`, `:80`, `:82-88`, `:93`, `:97-113`, `:103`,
`:116-175`, `annotation-state.test.ts` cases at 61, 72, 81, 93 and 108,
`index.ts:244-250`, `sr.ts:108-127`, `:118`, `:150`, `:153`, `:202-206`,
`marks.ts:41-43`, `sculpt.ts:1-7`, `:17-56`, `:62-96`,
`mark-documents.mjs:19`, `:25-39`, `:149-151`, `:357`, `:358`, `:386-397`,
`:412-415`, `:587`, `:597`, `:737-760`, `:840`, `:871`, `:975`,
`preview.rs:339-348`, `feature-availability.md:207-210`,
`public-api.md:331`, `:371`, `:375`, `use.html:977-987`, `BACKLOG.md:284`,
`:293`, `:451`, `:453`, `:454`, `AS_BUILT.md:6374`, F-263 plan lines 200 and
1756, `WORKFLOW.md:313`, `more.html:155`, `bin/ocelli.sh:70`.

## Pass 1 disposition

| Pass 1 | Disposition | Evidence |
|--------|-------------|----------|
| D1 eraser parity | Open | Body fixed at plan 66-76, 112-121, 204-208. Parity section 700-704 still lists "the eraser's per-annotation deleting memo against `:46`" as an observation this story establishes. Finding P2-D1 |
| D2 sculptor parity | Closed | Plan 77-92 and 122-133 state the 0.25 rad arc, the unused `minSpacing`, the radius rule and `referencedToolNames`, each checked by `sed -n` on the cited lines. The push's own rule is a new gap, P2-D3 |
| D3 store model | Closed, new finding | One record per image, CONTAINER root, `removeAnnotation`, `putAnnotations` at plan 249-279 and 400-405. The proposed batch cannot remove, P2-D9 |
| D4 record builder | Closed, new finding | Own path and IMAGE omission at plan 307-320. Reusing `markToGroup` contradicts the precision and result rules, P2-D4 |
| D5 angle | Closed | Plan 340-346, `sed -n 9643,9649p page.html` shows `draft.points.slice(0, 3)` |
| D6 rulings | Closed | Ruling 1 at plan 494-498 and AC6, ruling 2 at 262-267, ruling 3 at 503-506, ruling 4 at 298-301 and AC7. AC7's guard list is a nit, P2-N1 |
| D7 ring | Closed | Plan 213-224 gives analytic ellipse, angle, Cobb, height and ETDRS answers. Rotation is a new gap, P2-S2 |
| D8 stale reply | Open | Plan 284-289 says "carry the revision forward" with no source when no live note exists. Finding P2-D10 |
| D9 carrier | Closed, new findings | `notes` stays the derived view at plan 279-282. Folder open and Save are mutation routes the plan misses, P2-D7 and P2-D8. Rebuild granularity, P2-S1 |
| D10 citations | Closed | Each of the nine re-measured: `:55`, `:486`, `sr.ts:118`, test lines, `SENTENCE` 1225 and 1231-1246, no `use.html:962`, `BACKLOG.md:451`, plan 14-16, `fileIdentity` 5649-5652. New slips, P2-D11 |
| S1 eraser rows | Closed | AC1 at plan 514 has the two-mark and other-image cases, one unit (client CSS px) |
| S2 hit band | Open, now a defect | Routing is named only in `bindShape`. Finding P2-D2 |
| S3 spline push space | Open, now a defect | Control points named, but the push's space and unit are not. Finding P2-D3 |
| S4 lifecycle | Closed, new finding | Move and drag rows at plan 450, mutation list at 268-272, `markStudyChanged` at 290. One listed site does not exist, P2-D5 |
| S5 f32 | Reopened as new finding | Plan 350-352 says full doubles while 304-306 and 571-573 reuse `markToGroup`, which calls `pair()`. Finding P2-D4 |
| S6 alias | Closed | Freeze and unit case at plan 561-563 and the Tests row at 682 |
| S7 TypeScript geometry | Closed | Plan 139-146 |
| N1 tiers | Closed | Plan 662-674 name page JavaScript |
| N2 KIND | Closed | Plan 326-330, tracking text wins |
| N3 three documents | Closed | SH4 at plan 524 |
| N4 platform modifier | Closed | Plan 292-294 |

## Findings

### P2-D1. Defect. The Parity section still claims a per-annotation deleting memo this story does not have

Plan lines 700-704.

Evidence: the plan's own store (Scope 3, plan 267-276) records one put of the
image's whole record per gesture. There is no per-annotation memo anywhere in
the design. `sed -n 43,48p .../AnnotationEraserTool.js` shows `:46` is the
per-annotation `createAnnotationMemo` call, the exact behaviour the plan
departs from at plan 116-121. Listing it as an established observation is the
pass 1 D1 false parity claim with a qualifier attached.

Fix: replace the clause with "the eraser's 10 client px proximity against
`AnnotationEraserTool.js:38`, with the history grouping a named departure from
the per-annotation memo at `:46` and the ungrouped push at
`AnnotationTool.js:299`", and do not list `:46` as an observation established.

### P2-D2. Defect. A press inside the eraser radius or the sculptor circle but off the hit band is never routed

Plan lines 209-213, 241-243, 594-595, AC1 at 514, AC2 at 515.

Evidence:
- `sed -n 10583,10586p page.html`: the mark's hit stroke covers six screen
  pixels around the path. The eraser radius is 10 px, and the sculptor circle
  is `min(clientWidth, clientHeight) / 24`, about 33 px on an 800 px cell.
- `sed -n 9016,9032p page.html`: a press not on a mark falls through
  `onPointerDown` (`:8994`) and starts a `drag` whose `mode` is the tool, so a
  DRAW kind with no draft branch does whatever the default drag does.
- `grep -n onPointerDown .claude/plans/F-284-design.md` is empty.

So a press 7 to 10 px from an edge does not erase, and most sculptor presses
(the circle touches the contour from outside the band) do not push. AC1 and
AC2 press on the hit band itself, so both pass on that wrong implementation.

Fix: route the eraser and the sculptor in `onPointerDown` (`page.html:8994`)
before the generic `drag`, as well as in `bindShape`. Add to AC1 a press 8
client px from the rectangle's edge (outside the 6 px band, inside 10) that
erases, and to AC2 a press whose circle touches the contour from outside the
band that pushes, each with the wrong implementation "routing only in
`bindShape`".

### P2-D3. Defect. The push's space, unit and insertion rule are unstated, so AC2's hand-computed points cannot be derived

Plan lines 233-243, 397-399, 542-549, AC2 at 515, Tests rows 680-681.

Evidence:
- The proposed `sculptPush(points, x, y, radius, minSpacing)` takes one
  circle. Note points are image space (`page.html:9367`), the cursor is a
  client circle, and `sed -n 9685,9696p page.html` scales x by `aspectX` and y
  by `aspectY`, so the client circle is an image ellipse on a non-square
  aspect. The plan says the circle is "converted between client and image
  space" (plan 546-547) but a circle signature cannot carry an ellipse.
- `minSpacing = 1` has no unit (client px or image px).
- A floor is not an insertion rule. The plan rejects the reference's 0.25
  rad arc (plan 124-127) and puts nothing in its place, so "hand-computed new
  points and insertions" (plan 681) has no specification to compute from.
  An implementation that inserts no points passes "no less than 1".
- The Tests row puts "the client-to-image cursor-circle conversion on a
  non-square aspect" in `sculpt.test.ts`, but that conversion is the page's
  `clientToImage` (`page.html:9667`), which `packages/core` cannot import.

Fix: state that the page maps the ring's points to client space through
`imageToClient`, calls `sculptPush` in client CSS px, and maps the result back
through `clientToImage`. State the insertion rule (for example arc samples on
the circle between the entry and exit points at a stated step, then any point
closer than `minSpacing` client px to its neighbour dropped). Move the aspect
case to the browser suite, or give the core test client-space inputs only, and
add "a push that inserts no points" to AC2's wrong-implementation column.

### P2-D4. Defect. Reusing `markToGroup` contradicts full precision, drawn order and result independence

Plan lines 304-307, 313-315, 350-352, 571-576, AC5 at 518.

Evidence:
- `sed -n 149,151p mark-documents.mjs`: `pair()` applies `fround`, and every
  `markToGroup` graphic goes through it (`:162`, `:171`, `:180`, `:189`,
  `:193`, `:196`, `:371`, `:388-389`, `:409`). Plan 350-352 says the record builder
  writes full doubles, while 304-306 and 571-573 say the group is the one
  `markToGroup` builds.
- `sed -n 164,180p mark-documents.mjs`: a rect is written as min and max
  corners and an ellipse as axis endpoints, and `markOf` (`:538-539`) reads
  the rect back normalised. A rect drawn bottom right to top left does not
  come back "exactly as drawn".
- `sed -n 161,162p`: the contour, spline and livewire ring is closed by
  appending the first point.
- `lengthNumber` (`:221`), `cobbNumber` (`:234`) and `circleNumbers`
  (`:318`) read
  `mark.result`, so the length, height, Cobb and circle groups change shape
  with the reply, which contradicts plan 314-315, "the record shape never
  depends on `mark.result`". The circle is accepted by `markToGroup`, so plan
  312-313 leaves its path ambiguous.

Fix: the record builder writes every kind's geometry through its own path, in
drawn order and full doubles, with no NUM read from `mark.result`, and reuses
only `markToGroup`'s concept codes and tracking items. Say the save path alone
calls `markToGroup`. Add to AC5 a rect drawn from its lower right corner and
a length before its reply, with the wrong implementation "a normalised rect or
an `fround` point".

### P2-D5. Defect. "Spline type change" is not a page mutation

Plan lines 269-270, 430, AC3 at 516, AC5 at 518 (carried from P3-AC5).

Evidence: `grep -n "splineType" page.html` shows the type set once, at
creation (`:9367`, `splineTypeToken(null)`), and read at `:9380`, `:9559`,
`:9589`, `:9617`, `:10226`. `grep -n "splineTypeSelect\|spline-type" page.html`
finds the element and `splineTypeChoice` only, no listener. No code changes a
placed spline's type, and the Cardinal scale lives in the token string
(`:9382-9384`, `"cardinal:" + scale`), not in a separate field.

So AC5's trigger "a spline whose type is changed to BSpline" cannot be
performed, and AC3's "spline type change pushes one entry" names a route that
does not exist.

Fix: either add the control to Scope (a type change on the selected spline,
with its put and sentence), or reword AC5 to "a spline drawn as BSpline and a
spline drawn as Cardinal with scale 0.7", name the departure from the extract,
and drop the type change from the put list. State that `SPLINE TYPE` and
`SPLINE SCALE` are parsed from the stored token.

### P2-D6. Defect. The store and the record builder load lazily and optionally, and the plan makes every mark commit depend on them

Plan lines 249-301, 582-586.

Evidence:
- `sed -n 8700,8708p page.html`: `@ocelli/core` is a dynamic `import` that
  resolves to `null` when the build is not served, with `LIBRARY_MISSING`
  sentences at `:1288` and `:1292-1293`.
- `sed -n 11048,11056p page.html`: `mark-documents.mjs` is likewise a lazy
  `import` that can resolve to `null`.
- `sed -n 10130,10152p page.html`: `addNote` is synchronous and needs neither
  module today, so every base mark draws and measures without the build.
- `grep -n "library build\|loadLibrary\|loadMarksModule" F-284-design.md` is
  empty.

With the store as the only carrier, either drawing becomes async on a module
load the plan does not name, or every mark is refused when the build is
absent, which is a regression of every shipped tool, or marks are drawn
without history, a quiet second behaviour.

Fix: state when both modules load (for example awaited once at folder open),
what a commit does before they resolve, and the library-absent answer: marks
still draw, undo, redo, eraser and sculptor report unavailable with a named
sentence. Add a state row and an AC row with the build absent, wrong
implementation "a mark refused, or silently not recorded, without the build".

### P2-D7. Defect. Opening a folder clears `notes` but the plan never resets the store

Plan lines 279-282 and the state table at 442-462.

Evidence: `sed -n 5169,5176p page.html`: `readFolder` calls `notes.clear()`
under the comment "The one point where the open folder's mark state starts
afresh". `grep -n readFolder F-284-design.md` is empty.

If the store survives, the first put after a new folder rebuilds `notes` from
records keyed by the old folder's `fileIdentity`, and Ctrl+Z after a folder
open restores the previous folder's marks into a history that spans folders.

Fix: `readFolder` replaces the store with `createAnnotationState()` at the
same point, and AC3 gains "open a second folder, Ctrl+Z does nothing and the
undo button is disabled", wrong implementation "history that crosses a folder
open".

### P2-D8. Defect. Save marks mutates notes outside a put, and the record drops `report`, so a later load duplicates marks

Plan lines 324-349, 434, AC5 at 518.

Evidence:
- `sed -n 11202,11209p page.html`: after a save the page sets
  `note.points = froundPoints(note).points` and
  `note.report = report.reference.sopInstance` on every saved note, with no
  put.
- `sed -n 11266,11270p page.html`: Load marks removes a note only when
  `note.report` is in the replaced set. `readDocuments` also sets `report`
  on loaded notes (`:11293`).
- The `99OCELLI` item list at plan 324-349 has no report reference.

Once `notes` is a view rebuilt from the store, the next put, undo or redo
drops `report`, and loading the successor document no longer replaces the
mark, so it appears twice. The plan's "Save marks ... Unchanged from phase 1"
(plan 434) is false for the view.

Fix: name Save as a commit that updates the records without a history entry,
or carry `report` as a `99OCELLI` UIDREF item and the fround points through a
non-history refresh. Add to AC5 "save, undo, redo, then load the saved
document over the page: no duplicate", wrong implementation "a lost
`report`".

### P2-D9. Defect. `putAnnotations` cannot remove, so Load marks that empties one image is not one entry

Plan lines 272-276, 400-405, 431, AC3 at 516.

Evidence: `sed -n 11266,11270p page.html`: Load marks first filters out
notes a newer report replaces, on any image, then places marks (`:11291`
on). A successor report whose marks sit on image B empties image A. The
proposed `putAnnotations(state, records)` only puts, and `removeAnnotation`
is "also one entry" (plan 276), so that load is two entries, against AC3's
"Load marks over several images is one entry". `contentTree` of a CONTAINER
with no children is not stated to be a valid empty record either.

Fix: make the batch take puts and removals together (for example
`putAnnotations(state, puts, removedIds)`), one entry, and add the
empty-one-image load to AC3 and the unit row.

### P2-D10. Defect. The revision carry-forward has no source when the restored note is absent from the view

Plan lines 284-289, 453, 469, AC3 at 516.

Evidence: the revision lives on the note (`page.html:10172`), not in the
record. `sed -n 10796,10808p page.html`: Delete aborts only video requests
(`cancelVideoMeasurement`), so a still-image reply stays in flight after an
erase, Delete or Remove. Sequence: draw (revision 1), move (revision 2, reply
slow), erase, undo. There is no live note to carry from, so the restored note
starts again, its remeasure takes 1. A second move takes 2, and the first
move's late reply (`current` at `:10188` matches id and revision) writes the
old shape's numbers onto the mark. This needs the rebuilt note to keep its
id, and the plan does not say whether rebuilt notes keep ids (the record has
no id item) or take fresh ones from `nextNote`.

Fix: one page-wide monotonic revision counter that is never reset (or fresh
ids from `nextNote` on every rebuild, with `selected` cleared), stated in
Scope 3. Add the draw, move, erase, undo, move case to AC3 with the wrong
implementation "revision restarted for a note not in the view".

### P2-D11. Defect. A misnamed function and two call-site citations

Evidence:
- Plan 316-317: "`imageItem` writes `sopInstance: info.sopInstanceUid || ""`
  (`page.html:11070`)". `grep -c imageItem page.html` is 0. The function is
  `markImage` at `page.html:11065`. `imageItem` is `mark-documents.mjs:202`
  and copies `image.sopInstance`.
- Plan 240: `clientToImage` is cited at `page.html:10622`, a call site. It is
  defined at `:9667`.
- Plan 291 and 432: `markStudyChanged` is cited at `page.html:10136`, a call
  in `addNote`. It is defined at `:11221`.

Fix: "`markImage` (`page.html:11065-11070`) passes `info.sopInstanceUid || ""`
to `imageItem` (`mark-documents.mjs:202`)", `clientToImage` at `:9667`,
`markStudyChanged` at `:11221`.

### P2-S1. Smell. Rebuild granularity on a put is unstated

Plan lines 279-289, 433.

Evidence: a put rebuilds `notes` from the trees (plan 280). Runtime fields
`result`, `pending`, `revision` and `error` (`page.html:10172-10175`) are not
in the record, so a rebuild of a whole image record resets every mark's label
and re-asks `/measure` for every mark when one mark moved. `remeasure` needs
the image object (`:10171`), and for a record whose image is not displayed
the plan names no lookup (the page's own pattern is `byKey` at `:11262`).

Fix: state that only notes whose record (or per-mark group) changed by
identity are rebuilt and re-measured, the rest keep their runtime fields, and
the image is found through a `noteKey` index over `allImages()`. Add "the
other marks' labels stay measured, no extra request" to AC2.

### P2-S2. Smell. Rect and ellipse near geometry under rotation

Plan lines 213-221, 534-540.

Evidence: `sed -n 9685,9696p page.html` rotates by `vp.rotation`, and the
sibling F-283 adds a rotation drag (`F-283-design.md:68`, `:86-87`), so two
client points no longer define a rect or an axis-aligned ellipse. The
signature `markNearGeometry(points, kind, x, y, radius)` does not say which
points it receives.

Fix: state that the page maps the four image-space corners (and the ellipse's
image-space axes) through `imageToClient`, and add a fixture at a
non-quadrant rotation with hand-computed distance.

### P2-S3. Smell. The ETDRS rebuild needs more than the centre

Plan lines 347-349.

Evidence: `sed -n 9466,9477p page.html`: the note carries `marks` from
`core.etdrsMarks(..., row, laterality === "L")` and `laterality`. The record
holds the centre only, so the rebuild must call `etdrsMarks` again with the
image's spacing, which the plan does not say.

Fix: state that the rebuild recomputes `marks` through `core.etdrsMarks`
(`page.html:9467`) from the centre, the image's row spacing and the stored or
recomputed laterality, and that a refusal there leaves the record and names
the sentence.

### P2-S4. Smell. Undo of Load marks leaves non-mark state unnamed

Plan lines 272-274, 456, AC3.

Evidence: `sed -n 11305,11307p page.html`: Load marks also writes
`keyImages`, `sessionDocuments`, and through `stableTracking` and
`sessionReplaced` (`:11262`, `:11275`) the session memory. None is in a
record. After an undo the key images stay and the session still remembers
the report.

Fix: state that key images and session document memory are outside history,
and add the undo-after-Load case to AC3 reading the key-image list, so the
behaviour is chosen rather than incidental.

### P2-N1. Nitpick. AC7's guard list omits the move and drag

Plan line 520 lists modal, draft and note input. Scope 3 (plan 300-301) and
the state table (plan 450) also refuse during an in-flight handle move or
drag. Add it to AC7.

## Counts and verdict

Defects 11, smells 4, nits 1.

Pass 1: 16 closed (D2, D3, D4, D5, D6, D7, D9, D10, S1, S4, S6, S7, N1 to
N4 counted as closed, with D3, D4, D9 and S4 spawning new findings), 4 open
(D1, D8, S2, S3), S5 reopened as a new finding.

Verdict: not ready. The record builder (P2-D4), the routing (P2-D2), the
push rule (P2-D3), the module loading (P2-D6) and the folder and save routes
(P2-D7, P2-D8) would each produce wrong behaviour the acceptance rows do not
reject, and AC5's spline trigger (P2-D5) cannot be performed on the page.
