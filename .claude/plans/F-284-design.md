# F-284, Annotation eraser, sculptor and visible undo and redo in the showcase

**Status**: approved
**Epic ref**: E38.72
**Sprint**: S49
**Estimate**: 3w

Extracted from F-263 phase 3. The operator split F-263 on 2026-11-14, and the
split's phase 3 scope and acceptance rows are retained in
`.claude/plans/F-263-design.md` until this dedicated design replaces them. The
source extract is `.claude/scratch/S49-design-extracts/F-284-from-F-263.md`
(185 lines). Rows carried from that extract keep their wording and are
renumbered, and each row names the F-263 row it came from. The extract's
`page.html` line citations were written against the tree before F-263 phase 1
landed, with F-283 still pending (`docs/sprints/BACKLOG.md:453`,
`docs/sprints/CURRENT_SPRINT.md:17`), so every line number in this plan is
re-measured against the current tree and the changed numbers are named where
they differ.

## Normative source, transcribed

The HLD names none of the three controls. What it does say, quoted.

Decision D13, `docs/hld/11-decision-log.md:34`:

> | D13 | The annotation type is a DICOM SR content tree | An internal model with SR adapters | Every measurement is interoperable by construction |

Parity surface, `docs/hld/B-parity-surface.md:25`:

> | Tool classes | ~63 | 26 annotation, 12 segmentation, 25 manipulation and utility |

The surface's own header, `docs/hld/B-parity-surface.md:20`:

> Measured from cornerstone3D v5.8.9 source. The accompanying backlog maps each of these to the story that covers it.

The surface does not name AnnotationEraserTool, SculptorTool or a history memo
as individual rows. The installed reference is 5.8.2, measured at
`tools/oracle/node_modules/@cornerstonejs/tools/package.json:3` and
`tools/oracle/node_modules/@cornerstonejs/core/package.json:3`.

Tier C, deviation D-07, `docs/hld/DEVIATIONS.md:24`:

> A third tier, **C, CPU**. The resolved tier may be `Cpu`, and every tier-gated feature declares its CPU answer

And `docs/hld/DEVIATIONS.md:98`:

> **What tier C claims.** A stack viewport renders, windows, scrolls and measures on the CPU.

The F-095 provider contract, `docs/lld/public-api.md:375`, quoted:

> F-095 adds `createAnnotationState`, `putAnnotation`, `annotationsForFrame`, `undoAnnotation` and `redoAnnotation` in `packages/core`. A record holds an id, a frame-of-reference UID and a content tree that has already passed `contentTree`. A blank id, a blank UID, or a refused tree returns nothing and does not write the previous state. Records for one UID come back in insertion order. Undo moves one successful put back. The first state has no undo. Redo restores that put. A new put drops the redo states. The module does not measure.

The F-093 sculpt module contract, `docs/lld/public-api.md:371`, quoted:

> F-093 adds `sculptVertex`, `eraseNearest` and `mipIndex` in `packages/core`. A polygon needs at least three points. The selected vertex moves by the raw pixel delta and the other points are copied. The caller list is not written. The nearest mark inside a positive radius is named. An equal distance keeps the earlier mark. The function does not delete the mark. The MIP index is the earlier maximum of the finite samples. One non-finite sample refuses the call. The module does not edit an annotation and it does not read a pixel.

The page-facing immutability sentence, `examples/folder-viewer/src/use.html:977`:

> Annotation state is immutable. Each call returns a new state or <code>null</code> for a refusal, and undo and redo are stacks on that state.

The tier answer F-263 phase 1 declared and this story repeats,
`docs/lld/feature-availability.md:207`:

> F-263 phase 1's measurement controls declare the same answer in every tier.

Cornerstone 5.8.2, the parity reference, read and cited:

- The eraser deletes every annotation of every tool whose
  `isPointNearTool(element, annotation, currentPoints.canvas, 10,
  interactionType)` accepts, then records a deleting memo per annotation
  through `AnnotationTool.createAnnotationMemo(element, annotation, {
  deleting: true })`, `tools/oracle/node_modules/@cornerstonejs/tools/dist/esm/tools/AnnotationEraserTool.js:38`
  and `:46`, and each memo ends in an ungrouped `DefaultHistoryMemo.push`,
  `tools/oracle/node_modules/@cornerstonejs/tools/dist/esm/tools/base/AnnotationTool.js:299`,
  so one click that removes two annotations is two undo steps in 5.8.2.
  Its tool name is `'Eraser'`, same eraser file `:55`.
- The sculptor is configured `minSpacing: 1` and
  `referencedToolNames: ['PlanarFreehandROI',
  'PlanarFreehandContourSegmentationTool']`,
  `tools/oracle/node_modules/@cornerstonejs/tools/dist/esm/tools/SculptorTool.js:20-24`,
  so the reference sculpts no spline and no livewire. Its inserted points
  are arc samples on the cursor circle between the crossing segment
  midpoints' angles, at a step of `(ae - a0) / count` with
  `count = Math.ceil(Math.abs(a0 - ae) / 0.25)`, so at most 0.25 rad with
  both arc ends as samples, same file `:229-233`, and its
  `minSpacing` only feeds `getMaxSpacing`
  (`tools/oracle/node_modules/@cornerstonejs/tools/dist/esm/tools/SculptorTool/CircleSculptCursor.js:39-40`,
  called at `SculptorTool.js:107`) whose stored value is never read,
  because `interpolatePointsWithinMaxSpacing` (`SculptorTool.js:310`) has
  no caller. The cursor radius defaults to
  `Math.min(element.clientWidth, element.clientHeight) / 24`
  (`CircleSculptCursor.js:25-26`) and shrinks to the pointer-to-contour
  distance near the contour (`:31-37`). Its tool name is `'SculptorTool'`,
  `SculptorTool.js:486`.
- The history memo is a ring of default size 50,
  `tools/oracle/node_modules/@cornerstonejs/core/dist/esm/utilities/historyMemo/index.js:8`
  (`constructor(label = 'Tools', size = 50)`). A push clears redo,
  same file `:125` (`this.redoAvailable = 0`). `undo()` and `redo()` on
  `BaseTool` delegate to it,
  `tools/oracle/node_modules/@cornerstonejs/tools/dist/esm/tools/base/BaseTool.js:236-241`.

The PS3.16 basis for the private coding scheme is carried from F-263's D6
(`.claude/plans/F-263-design.md:104-109`, retained in the extract at lines
44-51): TID 1410 and TID 1501 are Type Extensible, so additional CONTAINS
items beyond the template rows are permitted, and a private coding scheme
whose designator begins with 99 is permitted. D6 is quoted in Scope below.

## What the specification does not cover

The HLD is thin on viewer features and says nothing about any of the
following. Each decision below is this plan's or F-263's, not the
specification's.

- **Per-push winding normalisation, a departure from cornerstone3D 5.8.2.**
  The sculptor normalises the client ring clockwise by signed area on every
  push. 5.8.2 normalises only when a contour is stored
  (`updateContourPolyline`) and never in `SculptorTool.js`, so after a Flip H
  the reference pushes a stored contour outward over the cursor's far side,
  where this plan indents it. The departure is measurably better: the push
  goes where the cursor is on every view. The parity observation of the
  push direction excludes the flipped view.

- No eraser exists in the HLD. The 10 client-pixel radius and the per-kind
  near geometry (point, segment, rect edge, polygon path, analytic ellipse)
  are F-263 phase 3 scope, extract lines 6-15, matching the reference's
  literal `10` at `AnnotationEraserTool.js:38`. One erase gesture is one
  undo step (lead ruling on the eraser grouping). This is a stated
  departure from cornerstone 3D 5.8.2, which pushes one ungrouped memo per
  removed annotation (`AnnotationTool.js:299`), so one click there that
  removes two annotations is two undo steps. One step is taken because the
  showcase's eraser is a single corrective gesture and the showcase's undo
  reads as one action per gesture.
- No sculptor exists in the HLD. The cursor-circle push and the
  single-undo-step edit are F-263 phase 3 scope, extract lines 16-22. The
  push follows the reference's arc-sampling rule (`SculptorTool.js:229-233`),
  stated in full in Scope 2, and adds a `minSpacing = 1` drop
  filter, which is this plan's own decision: 5.8.2 never reads a spacing
  floor (`CircleSculptCursor.js:39-40`, `SculptorTool.js:310` uncalled), and
  the floor is taken so a push has a stated density floor. When the
  entry and exit angles are equal the reference's step division divides by
  zero (`SculptorTool.js:231`) and this plan's push is a no-op that
  commits nothing instead (lead ruling for pass 4). The
  cursor radius follows the reference's rule, the smaller of the element's
  client width and height over 24 (`CircleSculptCursor.js:25-26`), shrinking near
  the contour as the reference's `updateToolSize` does (`:31-37`).
  Sculpting splines and livewires goes past the reference's
  `referencedToolNames` (`SculptorTool.js:21-24`), per the lead ruling that
  freehand marks and spline control points are both pushed.
- No history stack, cap or key binding exists in the HLD. The 50-entry cap
  is F-263 ruling N13 (`.claude/plans/F-263-design.md:200`, "The history cap
  of 50 is ruled, not conditional on an answer."), matching the reference's
  `size = 50` at `historyMemo/index.js:8`. The Ctrl and Cmd key bindings and
  the guard order are F-263 ruling S4 (`.claude/plans/F-263-design.md:137-139`).
- The near test and the push live in TypeScript in `packages/core`, beside
  F-093's `sculptVertex` and `eraseNearest` (`docs/sprints/BACKLOG.md:284`,
  the F-093 row, done), because no Rust provider exists for page mark
  geometry (`grep -rnE "pub fn .*(sculpt|erase|distance_to)" crates/*/src`
  is empty) and the workflow's geometry-fixture row
  (`.claude/WORKFLOW.md:313`) names `crates/<crate>/tests/` for Rust. The
  area and length of a pushed contour are still computed once in Rust
  through the existing `remeasure` (`page.html:10170`).
- That the undo record carries colour, text size, spline control points,
  spline type and scale, livewire anchors and the ETDRS centre through
  locally coded `99OCELLI` items is F-263 decision D6. The saved TID 1500
  document stays exactly the phase 1 shapes, and page.html:996's sentence
  "Colour and text size are not saved." stays true for the document.
- What "visible" undo and redo means in the showcase (on-screen buttons or
  keyboard only) is not stated anywhere in the tree. Raised under Open
  questions.
- The peak bound of P3-AC6 is deliberately not written here. Who measures it
  and how is under Open questions, per the operator ruling that the bound is
  fixed from a measurement with an explicit margin, never from arithmetic.
  The lead ruling on the bound sets the fixpoint: before this story's review
  loop closes.
- The F-263 ownership note's instruction to store SCOORD points flat cannot
  be applied to record trees without widening `contentTree`, because
  `contentTree` refuses a SCOORD point array whose length is not the
  graphic's width (`packages/core/src/sr.ts:108-127`, the check at `:118`).
  Raised under Open questions, settled by lead ruling 3.

## Problem and reproducer

Concrete trigger. Open the folder viewer, draw a length and a freeform
contour with at least three points. There is no way to erase a single mark by
clicking near it, no way to push a drawn contour's middle with a drag, and no
undo for any of it. The Delete key removes only the selected mark
(`examples/folder-viewer/src/page.html:11399-11404`, `deleteSelected` at
`:10796`), which needs a prior selection click and removes nothing else.

Expected observation. An eraser control removes every mark whose drawn
geometry comes within 10 client pixels of the click, in one undo step. A
sculptor control pushes the nearest freehand or spline mark within
the cursor radius. Ctrl+Z steps the marks back through every committed
change, Ctrl+Shift+Z steps forward, and the history is capped at 50.

Current behavior. `grep -n "undo\|history\|erase\|sculpt"` over
`examples/folder-viewer/src/page.html` finds no control of any of the three
kinds. The only hit is a comment at `:7615` about flipping a waveform. The
page's marks live in the `notes` Map (`:1506`) with per-image keys from
`noteKey` (`:5665-5668`), appended by `addNote` (`:10130`), removed whole by
`deleteSelected` (`:10796`), and re-measured by `remeasure` (`:10170`). The
F-095 store exists in `packages/core` and is exported
(`packages/core/src/index.ts:244-250`) but the page imports nothing from it.

Source identity. This is a story because the eraser, sculptor and visible
undo are named deliverables of the one-viewer showcase
(`docs/sprints/BACKLOG.md:454`: "Annotation eraser, sculptor and visible undo
and redo in the showcase", 3w, depends on F-263 and F-095) and because
`examples/folder-viewer/src/more.html:155` already promises them by name:
"the eraser, the sculptor and visible undo still need controls".

## Scope, API and compatibility

### In scope

Carried from the extract's phase 3 scope (lines 4-88), with the extract's
stale line numbers re-measured.

1. **Annotation eraser** (new button id `tool-eraser`, a `DRAW` kind).
   Click: every mark whose drawn geometry comes within 10 client CSS
   pixels of the click is removed in one undo step (lead ruling on the
   eraser grouping, a departure from 5.8.2 named under "What the
   specification does not cover"). Client CSS px is the radius unit
   everywhere in this plan. The press is routed twice: in `onPointerDown`
   (`page.html:8994`) before the generic `drag` it would otherwise start
   (`:9019-9023`), and in `bindShape`'s pointerdown (`page.html:10577`),
   which hands an eraser press to the erase path before the select-and-move
   it would otherwise start (`:10621`). The `onPointerDown` route is what
   makes a press between the mark's six screen pixel hit stroke
   (`page.html:10583-10586`) and the 10 px radius erase: the mark's band is
   6 px, so a press 8 client px from the edge is off the band and on neither
   route but the eraser's. The near test is per kind geometry, measured in client space
   through `imageToClient` (`page.html:9685-9696`), which rotates by
   `vp.rotation` (`:9692-9694`): the page maps each mark's image-space
   geometry through `imageToClient` before the near test, so under the
   rotation drag the sibling F-283 adds (`F-283-design.md:68`, `:89`) the
   rect's four corners, the ellipse's two axis endpoints and the polygon
   path arrive as mapped client-space points and two client points under a
   non-quadrant rotation are never treated as an axis-aligned rect. The
   per-kind cases: a point distance for
   probe and text marks, segment distances for length, arrow, height and
   the two bidirectional axes, two segments for angle and Cobb, the four
   edges for a rect, the drawn polygon path for contour, spline and
   livewire (`shapeTag`, `page.html:10427-10434`, the polygon branch at
   `:10428`), and the analytic
   distance to the ellipse outline for circle and ellipse, which draw an
   SVG ellipse and have no sampled ring (`:10433`). The ETDRS grid's near
   geometry is its outer circle, the 3 mm ring of the constants at
   `packages/core/src/marks.ts:41-43`. A mark on another image or frame,
   not visible, is not erased. The near function lives in
   `packages/core/src/sculpt.ts` beside `eraseNearest`
   (`packages/core/src/sculpt.ts:62-96`), which keeps its contract
   (`docs/lld/public-api.md:371`) and stays unused by this control.
2. **Sculptor** (new button id `tool-sculpt`, a `DRAW` kind). Drag: the
   nearest freehand or spline mark within the cursor radius is pushed. The
   cursor radius follows the reference's rule, the smaller of the
   element's client width and height over 24
   (`CircleSculptCursor.js:25-26`), shrinking near the contour as the
   reference's `updateToolSize` does (`:31-37`), in client CSS px. The
   contour moves to the cursor circle's edge. The
   push runs entirely in client CSS px: the page maps the ring's points
   to client space through `imageToClient` (`page.html:9685-9696`),
   calls `sculptPush` with the circle's client centre and client radius,
   and maps the result back through `clientToImage` (`page.html:9667`),
   so the non-square aspect in both mappings (`:9690-9691` and
   `:9680-9681`) never turns the client circle into an image ellipse
   inside the push. The
   insertion rule, the reference's, so the ring is hand-computable
   (`SculptorTool.js:126-133`, `:219-233`, `CircleSculptCursor.js:50-57`):
   before the walk the push normalises the client ring's winding by
   computing its signed area as the reference's `getSignedArea` does
   (`utilities/math/polyline/getSignedArea.js:11-17`, the sign that
   `getWindingDirection.js:2-4` returns) and, when it is negative, walks a
   reversed working copy and reverses the result back, so the note's drawn
   order is kept. The reference stores every closed freehand, spline and
   livewire contour through `updateContourPolyline` with
   `targetWindingDirection: ContourWindingDirection.Clockwise`
   (`tools/annotation/planarFreehandROITool/drawLoop.js:149`,
   `closedContourEditLoop.js:110` and `:221`, `SplineROITool.js:628`,
   `LivewireContourTool.js:656`), which reverses the polyline when the
   measured direction disagrees
   (`utilities/contours/updateContourPolyline.js:33-35`), while this page
   keeps every ring in drawn order (AC5) and `imageToClient` negates x
   under `vp.flipH` and y under `vp.flipV` (`page.html:9689-9692`), the
   flips being live toggles (`page.html:4216`, `:4227`), so the
   normalisation is the push's own step. A spline push applies the same
   signed-area test to the control points in client space. The ring is
   then walked, every vertex whose distance to the circle's centre
   is less than the radius is removed, each in or out transition takes its
   angle from the centre to the crossing segment's midpoint
   (`getEdge`, `CircleSculptCursor.js:50-57`), not from a true circle and
   segment intersection, and the removed vertices are replaced by the arc
   samples between the entry angle and the exit angle. The press decides
   `external` per press as the reference does: for a closed ring
   `external` is `!containsPoint` on the client ring at the press
   (`SculptorTool.js:376-386`), so a press whose centre is inside the
   contour is internal and pushes the boundary outward. The exit angle is
   chosen at `SculptorTool.js:223-227` for both values: an external and
   closed push takes `aeAlt`, that is
   `a1 > a0 ? a1 - 2 * Math.PI : a1` (`:224`), and an internal push takes
   the increasing arc `a1 < a0 ? a1 + 2 * Math.PI : a1` (`:223`). When the
   walk finds more than one entry and exit pair, the crossings are paired
   by angle through `findNext`, the selections sorted by index and merged
   (`SculptorTool.js:235-271`), the selection count is taken once before
   the loop, a selection whose result has negative signed area is skipped
   when that count is above one (`:137-143`), only the first surviving
   selection is written before the push returns (`:147-149`), and when
   every selection is skipped the ring is unchanged and no entry is
   committed. The samples are
   `a0 + i * (ae - a0) / count` for `i = 0..count` with
   `count = Math.ceil(Math.abs(a0 - ae) / 0.25)` (`SculptorTool.js:229-233`),
   so the step is at most 0.25 rad and both ends of the arc are samples.
   When the entry and exit angles are equal, `count` is 0 and the
   reference's step division (`SculptorTool.js:231`) is `0 / 0`: this
   plan's push returns the ring unchanged and commits nothing (lead ruling
   for pass 4 on equal angles). Then, on the clockwise working copy and before
   it is reversed back to the note's drawn order, any point in the
   resulting ring closer than `minSpacing = 1`
   client px to its predecessor is dropped, the later point of the pair
   going and the predecessor kept. The
   `minSpacing` floor is this plan's own addition: 5.8.2 never reads a
   spacing floor (`CircleSculptCursor.js:39-40`, `SculptorTool.js:310`
   uncalled). A spline
   push moves the spline's control points, which are the note's own
   `points` (`page.html:9367`), not the evaluated ring, mapped through
   the same two conversions. The press is routed
   twice, like the eraser's: in `onPointerDown` (`page.html:8994`) before
   the generic `drag` it would otherwise start (`:9019-9023`), and in
   `bindShape`'s pointerdown (`page.html:10577`) before the select-and-move
   (`:10621`), so a press inside the cursor circle pushes instead of moving
   the mark. This matters because the circle touches the contour from
   outside the mark's six screen pixel hit stroke
   (`page.html:10583-10586`), so most sculptor presses are off the band.
   The mark is remeasured through the existing `remeasure`
   (`page.html:10170`) and the edit is one undo step. A drag that starts
   with no mark within the radius does nothing. The existing grip,
   `sculptVertex` (`packages/core/src/sculpt.ts:17-56`), stays for single
   vertex moves.
3. **Undo and redo.** The page's marks move into the F-095 annotation-state
   store, one `AnnotationState` for the page, with one record per image
   (lead ruling on the store model). The record id is the page's `noteKey`
   for that image, which is non-empty and stable (`noteKey` at
   `page.html:5665-5668` builds `fileIdentity(image.file) + "\0" +
   image.frame` from `fileIdentity` at `:5649-5652`), and the record's
   stored `frameOfReference` is the image's (0020,0052) value when the
   image has one and the same `noteKey` otherwise (the page already reads
   `image.info.frameOfReferenceUid` at `:13373`), so `putAnnotation`'s
   blank-key refusal at `packages/core/src/annotation-state.ts:64-65`
   never fires for it. The record tree is a CONTAINER root holding one
   per-mark group as a CONTAINS child per mark (`sr.ts:150` requires a
   null relationship on the root, `sr.ts:153` a relationship on every
   child). Grouping is the page's per-image key through `noteKey`, kept by
   lead ruling 2: the per-image lookup is the record whose id is the
   `noteKey`, read from the page's own index over `state.records`, not
   through `annotationsForFrame` (`annotation-state.ts:97-113`), which
   matches on `frameOfReference` exactly (`:103`) and would group images
   that share a UID. Every committed change to an image is a
   `putAnnotation` of that image's whole record, so create, handle move,
   text edit, text size (`page.html:10917`), spline control point add and
   delete, recolour, erase, Delete
   (`page.html:11399-11404`), Remove (button `:1024`, listener `:4311`)
   and sculpt each push exactly one history entry. No spline type control
   is added: the page sets a spline's type once at creation
   (`page.html:9367`) and no code changes a placed spline's type, so no
   type-change put exists. Load marks
   (`page.html:4313`) uses a new batch put that commits the records of
   every image it touches, puts and removals together, as one history
   entry, and a new
   `removeAnnotation` drops the record of an image whose last mark goes,
   also one entry, so no empty record is ever put. The batch needs the
   removals because Load marks filters `!note.report ||
   !replaced.has(note.report)` on every image's list (`page.html:11267`),
   so a successor report whose marks sit on image B empties image A. The
   store clears redo on any of them
   (`annotation-state.ts:93`, `redo: []`). The history is capped at 50,
   the oldest dropped (N13), matching the reference's HistoryMemo
   (`historyMemo/index.js:8`). The `notes` Map (`page.html:1506`) stays as
   the derived view the ink reads (`:10569`), rebuilt only on a put, an
   undo or a redo, so the store is read only on those commits and no
   per-redraw copy happens. A rebuild replaces only the notes whose
   per-mark group differs structurally from the group with the same
   tracking UID in the record list the view was last derived from, a
   baseline that moves on every put, batch put, `removeAnnotation`,
   `refreshAnnotations`, undo, redo and folder reset: each group is matched to its note
   by the tracking UID the builder carries on every group
   (`mark-documents.mjs:361-363`) and every note keeps
   (`page.html:10138`), and the comparison is structural, not by object
   identity, because `putAnnotation` stores `contentTree`'s validation
   copy (`annotation-state.ts:67`) and `copyItem` builds a new object for
   every node it keeps (`packages/core/src/sr.ts:145-166`), so after any
   put, undo or redo every group in a touched record is a new object and
   an identity comparison would degenerate to the record level. The
   other marks keep their
   runtime fields (`result`, `pending`, `revision` and `error`,
   `page.html:10172-10175`) and are not re-measured, and the image a
   rebuilt note needs, because `remeasure` requires the image object
   (`page.html:10170-10171`), is found through a `noteKey` index over
   `allImages()` like the page's own `byKey` map (`page.html:11259`). Undo
   and redo restore the record list, rebuild
   the notes from the trees through `recordGroupToMark`
   (`examples/folder-viewer/src/mark-documents.mjs:848`), the rebuild
   counterpart of `groupToMark`, give each
   rebuilt note its `revision` from the page-wide monotonic counter that
   never resets (lead ruling for pass 2 on revisions), and take every
   revision on the page from that counter, `remeasure`'s per-note
   increment at `page.html:10172` included, becoming
   `note.revision = ++revisionCounter`, so no per-note increment can
   collide with a counter-seeded rebuild, and give each rebuilt note a
   fresh id from `nextNote` (`page.html:1574`) with `selected` remapped
   through its tracking UID (`page.html:10138`), so a reply addressed to
   the erased note's id can never match the rebuilt one, including when
   no live note exists to carry a revision from, because an erase or a
   Delete aborts only the video requests (`cancelVideoMeasurement`,
   `page.html:10803`) and a still-image reply stays in flight
   (a reply is kept only while its note's revision
   equals the one it was asked under, the `current` gate at `:10188` and
   the drop at `:10192`), and re-measure through
   the existing `remeasure`. Undo and redo mark the study changed through
   `markStudyChanged` (`page.html:11221`). Load marks' key images
   (`page.html:11305`) and session document memory (`rememberReport`,
   `:11307`, with `stableTracking` at `:11275` and `sessionReplaced` at
   `:11262`) are outside the history: an undo after a Load marks restores
   the marks but not the key-image list or the session memory, which is
   chosen here, not incidental. Both modules a store commit depends on
   load once at folder open: `@ocelli/core` through `loadLibrary`
   (`page.html:8700`) and `mark-documents.mjs` through `loadMarksModule`
   (`page.html:11049`), each a dynamic import that resolves to null when
   its build is absent (`:8703-8704` and `:11050-11054`). `readFolder`
   (`page.html:5169`) awaits both before `beginOpen` (`page.html:5195`),
   with a new `if (generation !== currentGeneration) return false` after
   the await, matching the function's boolean return at `page.html:5292`
   (`generation` is taken at `page.html:5170` and the read loop's own
   check is at `:5209`), so no image displays and no commit
   precedes resolution while the build is present and no mark is ever
   drawn outside the store in that window. With the build absent, a
   commit keeps today's behaviour: the mark draws and measures
   through `addNote` (`page.html:10130-10152`), which needs neither
   module, and the put is skipped, so the commit is not in history (lead
   ruling for pass 2 on the absent build). When the build is absent,
   marks still draw and undo, redo, the eraser and the sculptor report
   unavailable with named sentences added to the page's sentences dict
   (`page.html:1225`), beside the existing `LIBRARY_MISSING`
   (`page.html:1288`) and the save and read sentences (`:1292-1293`).
   Opening a folder resets the store: `readFolder` (`page.html:5169`)
   replaces the store with a fresh `createAnnotationState()` at the same
   point it clears `notes` (`page.html:5176`, under the comment at
   `:5171`), so history never crosses a folder open, and `readFolder`'s
   own `keyImages.clear()` (`page.html:5177`) matches the key images
   being outside history. Save marks (`page.html:4312`) is a commit
   without a history entry: after the document is written, a
   `refreshAnnotations(state, puts)` gives each saved mark's record the
   `REPORT` UIDREF item, and the view's saved notes take the saved
   `report` (`page.html:11208`) while the refresh moves the view's
   baseline record list with them, so a put after a save does not
   re-measure the saved marks, because every `putAnnotation` pushes a
   history entry and clears redo (`annotation-state.ts:92-93`) and the
   stored records are frozen, so neither a put nor a direct record write
   can express it. The save stops writing `froundPoints` into the notes
   (`page.html:11207`), which the page writes today because Graphic Data
   is FL and a second save writes the same numbers
   (`page.html:11200-11201`): `fround` is idempotent, so the records'
   full doubles keep saving the same numbers and the view and the store
   agree on the drawn points. A later load removes a
   note only when its `report` is in the replaced set
   (`page.html:11267`), so a rebuilt note without `report` would make
   the saved mark appear twice.
   A refused change pushes
   nothing. The key branch for undo and redo follows the page's existing
   platform rule for the modifier, Ctrl on Windows and Linux and Cmd on
   macOS (`page.html:10588-10593`, the spline chord's own rule), and sits
   after the modal and
   `typingTarget` guards (`page.html:11384` and `:11385`) and before the
   modifier guard (`:11386`) (F-263 S4, whose numbers 6851-6853 are
   superseded by these). The branch and the on-screen undo and redo
   buttons (new ids `undo-button` and `redo-button`, beside the marks
   buttons `page.html:998-999`, lead ruling 4) do nothing while a modal,
   a draft, a note input or an in-flight handle move or drag is open.
4. **The undo record carries every page kind with nothing lost** (F-263 D6).
   Each image's record tree is a CONTAINER root holding one group per mark
   (lead ruling on the store model). The record builder writes every
   kind's group itself, in drawn order and at full double precision, with
   no NUM read from `mark.result` (lead ruling for pass 2 on the record
   builder). It reuses only `markToGroup`'s concept codes and tracking
   items (`mark-documents.mjs:360-363`). Building a record group through
   `markToGroup` is rejected because `pair()` applies `fround`
   (`mark-documents.mjs:149-151`) and every `markToGroup` graphic goes
   through it (`:161-162`, `:171`, `:180`), a rect is written as its min
   and max corners (`:164-171`) and an ellipse as its axis endpoints
   (`:173-180`), so a rect drawn bottom right to top left does not come
   back as drawn (`markOf` reads it back normalised at `:538-539`), the
   contour, spline and livewire graphic is closed by appending the first
   point (`:161-162`), and the length, Cobb and circle groups' NUMs read
   `mark.result` (`lengthNumber` at `:221-222`, `cobbNumber` at
   `:234-235`, `circleNumbers` at `:318-319`), so those groups change
   shape with the reply. Only the save path calls `markToGroup`
   (`mark-documents.mjs:357`). The kinds `markToGroup` refuses for the
   document name the same gaps this builder closes: angle and ETDRS are
   not in `SAVED_KINDS`
   (`mark-documents.mjs:25-39`, the gate at `:358`), and a bidirectional
   is refused before its `/measure` reply lands and on any uncalibrated
   image (`:386-397`). The builder also omits
   the IMAGE child when either UID is empty: `markImage`
   (`page.html:11065-11070`) passes `sopClass: info.sopClassUid || ""`
   (`:11067`) and `sopInstance: info.sopInstanceUid || ""` (`:11068`) to
   `imageItem` (`mark-documents.mjs:202`), and
   `contentTree` refuses an IMAGE item whose `sopClass` or whose
   `sopInstance` is empty (`packages/core/src/sr.ts:203-206`), and an
   image can carry a SOP Instance UID and an empty SOP Class UID
   (`examples/folder-viewer/src/preview.rs:3873-3878`, `sopClassUid` read
   independently of `sopInstanceUid`), so without the omission every mark
   on such an image is refused inside `putAnnotation`, where today
   `addNote` draws it. The private coding
   scheme is `99OCELLI`. TID 1410 and TID 1501 are both Type
   Extensible, so additional CONTAINS items beyond the template rows are
   permitted, and the locally coded items are:
   - a CODE item (99OCELLI, `KIND`, the page kind name) on every group, so
     angle, ETDRS, spline and livewire records name their kind and the
     rebuild needs no inference from the graphic or the NUMs. The tracking
     text wins when the two disagree: the rebuild reads the kind from the
     tracking text (`mark-documents.mjs:597`), which the save path writes
     at `:360`, so the KIND item is carried for readers of the tree alone
     and the two never disagree by construction,
   - a TEXT item (99OCELLI, `COLOUR`) carrying the mark's colour,
   - a NUM item (99OCELLI, `TEXT SIZE`) carrying the text size in the unit
     "1",
   - for a spline, a SCOORD POLYLINE item (99OCELLI, `SPLINE CONTROL POINTS`)
     holding the control points, a CODE item (99OCELLI, `SPLINE TYPE`)
     holding the spline's stored type token (`page.html:9367`, built by
     `splineTypeToken` at `page.html:9379`), and a NUM item (99OCELLI,
     `SPLINE SCALE`). The rebuild parses both the type and the Cardinal's
     scale from the stored token, whose Cardinal form carries the scale in
     the token string (`page.html:9384`),
   - for a livewire, a SCOORD POLYLINE item (99OCELLI, `LIVEWIRE ANCHORS`)
     holding the anchors,
   - for a mark the save path has written to a document, a UIDREF item
     (99OCELLI, `REPORT`) carrying the saved document's SOP Instance UID
     (`page.html:11208`), written by Save marks' non-history refresh, so
     the rebuild restores `note.report` and Load marks' replacement filter
     (`page.html:11267`) keeps working,
   - for an angle, the three points (first arm end, vertex, second arm end)
     as the group's own POLYLINE graphic until F-263's OQ1 (the plain
     angle's measurement code, `.claude/plans/F-263-design.md:1756`) is
     answered, so the record is complete without a NUM. The extract's
     "four arm points" is corrected by re-measurement: the page's angle
     note holds three points (`page.html:9645-9648`, the vertex label at
     `:10536`),
   - for an ETDRS grid, the centre as a POINT graphic and a NUM item
     (99OCELLI, `ETDRS ROW SPACING`, unit "mm") carrying the row spacing
     the placement read from the image it was placed on (`placeEtdrs`
     reads `facts.calibrationRow` at `page.html:9451`, and `facts` is
     `vp.shownFacts`, the displayed image's facts, `page.html:9448`), the
     radii being the
     fixed constants `packages/core/src/marks.ts:41-43` holds (0.5, 1.5 and
     3 mm, re-measured on the current tree). The rebuild recomputes the
     note's `marks` and `laterality` through `core.etdrsMarks`
     (`page.html:9467`) from the record's centre and the record's stored
     row spacing, never the displayed image's facts, because an undo can
     run while an image of another spacing is displayed and the note
     draws from its stored `marks` (`page.html:9476-9477`), which nothing
     recomputes on display. Laterality is recomputed through
     `etdrsLaterality` (`page.html:9483-9485`, which returns "" today, so
     nothing is lost now). A refusal
     there (`!built.ok`, `page.html:9468-9470`) leaves the record in the
     store and reports the named sentence.
   The record builder writes the drawn points at full double precision, in
   drawn order, not through `pair()`'s `fround` (`mark-documents.mjs:149-151`),
   so a restored mark is the drawn one exactly (lead ruling on precision).
   The written document does not carry these items: the save path alone
   calls `markToGroup` (`mark-documents.mjs:357`), which builds the bare
   standard group, so Save marks writes exactly the shapes phase 1
   delivered. The rebuild path reads the record's tree through
   `recordGroupToMark` (`mark-documents.mjs:848`), a separate function beside
   `groupToMark`, which needs no image reference and no SOP Instance UID, so
   a mark on an image without either still round-trips.
5. **Phase 3 files.** `packages/core/src/sculpt.ts` and its test,
   `packages/core/src/annotation-state.ts` and its test (the cap and the
   sharing), the record builder beside the converters in
   `examples/folder-viewer/src/mark-documents.mjs`, `page.html` for the two
   controls, the undo wiring and the sentences, the new browser suite, and
   `bin/ocelli.sh`.
6. **Dependencies and verification.** Depends on the F-095 store's exports at
   `packages/core/src/index.ts:244-250` (re-measured, the extract said 246 to
   250), and on phase 1's kinds for the record builders. The merge points of
   F-263's S7 apply to `onKey` and `renderInk`, re-measured at
   `page.html:11331` and `:10326`, with `pointReadout` at `:9699`.

### Explicit non-goals

Carried from the extract's non-goals (lines 92-106).

- No segmentation tool class control: F-251 and F-264.
- No crosshair, reference cursor or MIP jump, no trackball, volume rotate,
  orientation controller or volume cropping.
- No ultrasound directional, pleura B-line or video redaction control.
- No change to the remote route's own behaviour: while `vp.remoteDisplayed`
  is true (`page.html:1986-1990`) every new control refuses with a named
  sentence on `#remote-state`, beside F-202's existing refusal set. No new
  wasm export, no pixel across the boundary, no second viewer page.
- No tolerance change and no new deviation.
- No spline type control: the page sets a spline's type once at creation
  (`page.html:9367`) and no listener changes a placed spline's type, so
  the extract's P3-AC5 trigger (extract line 133, "a spline whose type is
  changed to BSpline") is reworded to two drawn splines (lead ruling for
  pass 2 on the spline type).
- The saved TID 1500 document format does not gain the locally coded items.

### Proposed new public surface

All names below are proposals for functions that do not exist yet, stated so
the reviewer can check them as new. Everything else named in this plan is
measured in the tree.

- `packages/core/src/sculpt.ts` gains one exported near test, proposed name
  `markNearGeometry(points, kind, x, y, radius)`, returning a boolean or
  null on the same refusal style as `eraseNearest`
  (`packages/core/src/sculpt.ts:62-96`): non-finite inputs and a
  non-positive radius refuse. The `points` are the mark's client-space
  points the page mapped through `imageToClient`, so the signature needs
  no viewport, no rotation and no aspect input.
- `packages/core/src/sculpt.ts` gains one exported push, proposed name
  `sculptPush(points, x, y, radius, minSpacing)`, returning the new point
  list or null, with `minSpacing = 1` the caller-supplied floor. Every
  argument is client CSS px: `points` is the ring mapped to client space,
  `x` and `y` the circle's client centre and `radius` its client radius,
  so no conversion happens inside the function.
- `packages/core/src/annotation-state.ts` gains the cap as a module constant,
  proposed name `ANNOTATION_HISTORY_CAP = 50`, applied inside `putAnnotation`,
  `undoAnnotation` and `redoAnnotation`, a proposed `removeAnnotation(state,
  id)` for an image whose last mark goes, and a proposed batch put,
  proposed name `putAnnotations(state, puts, removedIds)`, that commits
  several images' record puts and record removals together as one history
  entry (lead ruling on the store model), because a Load marks can empty
  an image while it fills another (`page.html:11267`), and a proposed
  `refreshAnnotations(state, puts)` that replaces the named records in
  `records` by id through the same `contentTree` validation and leaves
  `undo` and `redo` untouched, for Save marks' non-history refresh
  (`page.html:11207-11208`), which no existing function can do because
  `putAnnotation` always pushes the prior list onto `undo`
  (`annotation-state.ts:92`) and clears `redo` (`:93`).
- `examples/folder-viewer/src/mark-documents.mjs` gains the record builder and
  the record rebuild `recordGroupToMark`, both exported, beside `markToGroup`
  (`:357`) and `groupToMark` (`:587`).

### Compatibility

All existing local routes, suites and sentences are untouched. `DRAW` and
`TOOLS` grow (`page.html:1130` and `:1180`), so every loop over `TOOLS`, for
example `syncToolButtons` (`page.html:5097`), picks the new buttons up by id,
and the page pins in `examples/folder-viewer/tests/preview.rs` that name tool
sentences (`:339-348`) gain the new sentences by name in the same change,
including the undo and redo buttons' entries. The
keys of existing controls do not move. The saved document format does not
change, and the bidirectional group is a shape the existing
`readTid1500Groups` already decodes (imported at `mark-documents.mjs:19`).
The page's sentence at `page.html:996` that colour and text size are not
saved stays true, because the local items ride the record only.

## Consumer and provider map

| Consumer / entry point | Concrete provider | Caller context / policy | Observable output |
|------------------------|-------------------|-------------------------|-------------------|
| Eraser click in `page.html` | New near function in `packages/core/src/sculpt.ts` beside `eraseNearest` | Client-space coordinates from `imageToClient` (`page.html:9685`), radius 10 client CSS px, press routed in `onPointerDown` (`page.html:8994`) and in `bindShape` (`page.html:10577`) | Mark ids to remove, in one undo step |
| Sculptor drag in `page.html` | New push in `packages/core/src/sculpt.ts`, `sculptVertex` (`sculpt.ts:17-56`) unchanged for single vertices | `minSpacing = 1`, this plan's floor, cursor radius per `CircleSculptCursor.js:25-26` and `:31-37`, a spline push moves control points, the client ring normalised clockwise by signed area before the walk, `external` decided per press by containment (`SculptorTool.js:376-386`), several crossings paired by angle and merged (`SculptorTool.js:235-271`), press routed in `onPointerDown` (`page.html:8994`) and in `bindShape` (`page.html:10577`) | New point list, then `remeasure` (`page.html:10170`) |
| Page mark writes (create, move, text edit, text size, spline control point add and delete, erase, Delete, Remove, recolour, sculpt) | `putAnnotation` (`annotation-state.ts:58-94`) via the record builder in `mark-documents.mjs` | One record per image, one put per committed change, record id per Scope item 3, tree a CONTAINER root of per-mark groups the record builder writes itself, reusing only `markToGroup`'s concept codes and tracking items (`mark-documents.mjs:360-363`), plus the `99OCELLI` items | The store's new state, redo cleared (`annotation-state.ts:93`) |
| Load marks over several images (`page.html:4313`) | `readTid1500Groups`, `recordGroupToMark`, then the batch put `putAnnotations(state, puts, removedIds)` covering the puts and the removals of every emptied image (`page.html:11267`) together | All touched records committed as one history entry, puts and removals alike | The store's new state, one undo step for the whole load |
| Undo and redo keys in `onKey` (`page.html:11331`) and the `undo-button` / `redo-button` clicks | `undoAnnotation` and `redoAnnotation` (`annotation-state.ts:116-175`) | Branch between the guards at `page.html:11384-11385` and the modifier guard at `:11386`, platform rule per `:10588-10593`, refused while a move or drag is live | Rebuilt marks through `recordGroupToMark`, a fresh id from `nextNote` for each rebuilt note and its revision from the page-wide counter, re-measured, study marked changed (`page.html:11221`) |
| Per-image mark lists for drawing | The `notes` Map (`page.html:1506`), the derived view rebuilt from the store on a put, undo or redo, only the notes whose per-mark group differs structurally from the same tracking UID's group in the record list the view was last derived from rebuilt and re-measured, a baseline every commit moves (Scope 3) | The ink reads the notes (`page.html:10569`), the store is read only on those commits | Marks for the displayed image, no per-redraw copy |
| Save marks (`page.html:4312`) | `markToGroup` (`mark-documents.mjs:357`, the save path's own caller) and `writeTid1500Groups`, then `refreshAnnotations(state, puts)` | The document shapes are unchanged from phase 1, no local items written to the document. After the download starts, each saved mark's record gains a `99OCELLI` UIDREF item (`REPORT`) carrying `report.reference.sopInstance` (`page.html:11208`) through `refreshAnnotations`, which touches no history entry, and the view's saved notes take the saved `report` (`page.html:11208`) while the save stops writing `froundPoints` into the notes (`page.html:11207`), so view and store agree on the full-double drawn points | The TID 1500 document, unchanged shapes, and records whose rebuild keeps `note.report`, so a later load does not duplicate a mark |
| Existing browser suites | Unchanged providers | SH-AC3 | Pass with local expectations unchanged |

Units, rounding, selection and conversion stay owned where they are today:
the pixel arithmetic stays once in Rust and none of these controls reads a
pixel, selection stays the page's `selected` id (`:10796` uses it), and the
per-kind geometry conversion stays in `imageToClient`.

## State transitions and invariants

| Entry point / starting state | Input or event | Resulting state and output | Refusal and preserved state |
|------------------------------|----------------|----------------------------|-----------------------------|
| Eraser active, marks on the displayed image | Click within 10 client px of drawn geometry | Those marks removed, one history entry, ink redrawn | No mark near: no entry, nothing changes |
| Sculptor active, a mark within the cursor radius | Drag | Points pushed by the reference's rule as Scope 2 states it: the client ring normalised clockwise by signed area before the walk (this plan's departure, What the specification does not cover) and the result reversed back, `external` decided per press by containment (`SculptorTool.js:376-386`), several crossings paired by angle and merged (`SculptorTool.js:235-271`), the vertices inside the circle replaced by the arc samples, then the minSpacing drop on the clockwise working copy before the reversal back, one history entry, remeasured | No mark within the radius: the drag does nothing, no entry. Equal entry and exit angles: the ring is returned unchanged, no entry. Every selection skipped for negative signed area: the ring is unchanged, no entry |
| Any tool, marks present | Ctrl+Z or Cmd+Z, per the platform rule `page.html:10588-10593` | Records restored to the previous list, marks rebuilt and re-measured, study marked changed | Empty undo stack: nothing happens, no error surface |
| Undone at least once | Ctrl+Shift+Z or Cmd+Shift+Z, per the platform rule | The undone put is re-applied, study marked changed | Empty redo stack: nothing happens |
| Handle move or drag in flight | Ctrl+Z or the undo button | Refused, no entry, the live gesture finishes on its own notes | Not applicable |
| Undo or redo button, empty stack | Click | The button is disabled (lead ruling 4), nothing happens | Not applicable |
| Modal, draft or note input open | Ctrl+Z, or the undo or redo button | The guards at `page.html:11384-11385` return first, the branch and the buttons never run | Not applicable |
| Undo while a `/measure` reply is in flight | Ctrl+Z | The rebuilt note takes a fresh id from `nextNote` and its revision comes from the page-wide counter that never resets, the late reply cannot match and is dropped, the restored mark shows its own measurement | Not applicable |
| Library build absent | Draw a mark | The mark draws and measures through today's `addNote` path (`page.html:10130-10152`), the put is skipped and the commit is not in history, undo, redo, the eraser and the sculptor report their named unavailable sentence | Marks keep today's behaviour |
| A folder opens (`readFolder`, `page.html:5169`) | Folder read completes | `notes` cleared (`page.html:5176`) and the store replaced with a fresh `createAnnotationState()` after both modules resolve (awaited before `beginOpen`, `page.html:5195`), so no history crosses the folder open | Not applicable |
| Save marks completed (`page.html:4312`) | Download started | Each saved mark's record gains the `REPORT` UIDREF item through `refreshAnnotations(state, puts)`, the view's saved notes take the saved `report`, the refresh moves the view's baseline record list with them, and the save stops writing `froundPoints` into the notes, with no history entry | Not applicable |
| Any state | A new committed put, or a batch put | Redo discarded (`annotation-state.ts:93`), and only the notes whose per-mark group differs structurally from the same tracking UID's group in the record list the view was last derived from are rebuilt and re-measured, a baseline every put, batch put, `removeAnnotation`, `refreshAnnotations`, undo, redo and folder reset moves | Refused put (`annotation-state.ts:64-71`): state unchanged, no entry |
| 50 history entries | One more committed put | The oldest entry is dropped, depth stays 50 | Not applicable |
| Load marks placing marks on several images | `putAnnotations(state, puts, removedIds)` batch put | All touched records committed, puts and removals alike, one history entry | Not applicable |
| `vp.remoteDisplayed` true (`page.html:1986-1990`) | Any new control, including the undo and redo buttons | Named refusal on `#remote-state` | Local image and marks unchanged |
| Image without (0020,0052) | Mark committed | Record id and stored frame of reference both the page's `noteKey` | No refusal: the key is non-empty and stable |

Invariant spanning consumers: the store is the only carrier of mark history.
There is no second store and no sidecar (F-263 D6), and the record list the
save path reads is the same list the undo path restores.

## Ownership, commit and recovery

| Resource or visible state | Acquired or staged by | Lifetime identity | Observable commit point | Failure and duplicate-operation behavior |
|---------------------------|-----------------------|-------------------|-------------------------|------------------------------------------|
| An image's mark record | The tool's completion path, the batch put for Load marks, `refreshAnnotations(state, puts)` for the Save refresh | The record id (the page's `noteKey`) and its frame of reference, never an address | The `putAnnotation` or `putAnnotations(state, puts, removedIds)` push, the record removal, the `refreshAnnotations(state, puts)` Save refresh and the ink redraw, which moves the view's structural baseline to the new record list with it | A refused shape, cap or outline writes nothing, a repeat draw re-puts the same record id |
| A `/measure` reply | The request loop | The record id plus the `revision` ticket | The label text written to the mark and the ink | A stale reply is dropped by the revision rule, the label keeps its last value, and every revision on the page comes from the page-wide counter that never resets, `remeasure`'s included, while a rebuilt note takes a fresh id from `nextNote`, so an old reply cannot match |
| The `AnnotationState` history | The page, one global store | The store's identity, not an address | The history entry pushed before the committed change | A cap of 50 drops the oldest, a refused change pushes nothing, redo empties on a new change, and the store is replaced where `readFolder` clears `notes` (`page.html:5176`) |
| The `@ocelli/core` and `mark-documents.mjs` modules | `loadLibrary` (`page.html:8700`) and `loadMarksModule` (`page.html:11049`), awaited by `readFolder` before `beginOpen` (`page.html:5195`) | The resolved module references, never an address | Both resolved, or the named unavailable sentence reported | Absent build: marks still draw, undo, redo, the eraser and the sculptor report unavailable |
| The saved documents | `mark-documents.mjs` | The SOP Instance UID of each written document | The download started | A refused kind is counted and named, nothing partial is written |

Carried from the extract's ownership notes (lines 156-174), with the same
rows re-measured where they cite lines.

Validation preceding a visible return. Every new control validates its inputs
before it writes: the eraser's radius before the scan, the sculptor's radius
and `minSpacing` before the push, the record builder's trees through
`contentTree` inside `putAnnotation` (`annotation-state.ts:67`). A refused
request never replaces the last usable mark, label or layer. An identical
repeat request (a second click at the same point with nothing left near it)
is a no-op that pushes no entry.

The copy bound. `putAnnotation` today deep-copies the whole record list twice
and every undo step once per put (`annotation-state.ts:68`, `:80` and
`:82-88`), and there is no cap in the module. The changed store structurally
shares unchanged immutable records and copies only the changed record, per
the extract's ownership note (lines 176-184). Point pairs stay pair objects
and `contentTree`'s contract is not widened (lead ruling 3, decision D13).
Peak is measured, not
estimated. The earlier arithmetic bound in F-263's S11
(`.claude/plans/F-263-design.md:168-171`) is rejected by that note because it
omitted the full record-list snapshots and pair-object overhead, so no number
appears in this plan. Per the lead ruling on the bound, the implementer
measures the peak on the actual changed store with the scratch
`node --expose-gc` harness, records the workload, the measured figure and the
chosen margin in the source beside the store and in a permanent test, and the
bound is fixed before this story's review loop closes. The harness needs no
idle host, so it is not part of the end-of-sprint measurement batch.

## Numbered acceptance inventory

Rows AC1 to AC5 carry F-263's P3-AC1 to P3-AC5 with their wording. Row AC6
carries P3-AC6 with its wording, minus the number it never had, and minus
its flat-points requirement by lead ruling 3, which keeps the point pairs
and lets identity sharing carry the bound. Rows SH1 to
SH5 carry the shared rows SH-AC1 to SH-AC5. AC7 is added for the on-screen
undo and redo buttons (lead ruling 4). AC8 is added for the library build
absent (lead ruling for pass 2 on the absent build). AC5's spline trigger
is reworded from the extract's type change to two drawn splines, and AC3's
put list drops the type change, both because the page has no type-change
route (lead ruling for pass 2 on the spline type). Line citations inside
the wording
are re-measured on the current tree where the extract's numbers were stale,
and each replacement is named.

| ID | Trigger and expected behavior | Test / observation | Wrong implementation rejected | Evidence stage / owner |
|----|-------------------------------|---------------------|-------------------------------|------------------------|
| AC1 (from P3-AC1) | Eraser: draw a length and a rectangle, press on the rectangle's hit band within 10 client CSS px of its edge but farther than 10 px from the length, the rectangle is removed and the length stands, and one Ctrl+Z restores it with its measured label. A second case draws two marks within 10 px of one click: one click removes both and one Ctrl+Z restores both. A third case has a mark on another image within 10 px of the click's geometry: it is not erased. A fourth case presses 8 client px from the rectangle's edge, outside its six screen pixel hit stroke (`page.html:10583-10586`) and inside the 10 px radius: the rectangle is still erased, because the press routes through `onPointerDown` (`page.html:8994`), not only through `bindShape` | Browser case reading the notes count and the ink before, between and after, plus a unit test on the per-kind near function for the segment, rect-edge and analytic-ellipse cases | A removal keyed on a representative point only, a removal that also takes the farther mark, one undo entry per removed mark (5.8.2's behaviour), a press that moves the mark instead of erasing, routing only in `bindShape`, or an undo that does not restore | Implementation, then integrated browser |
| AC2 (from P3-AC2) | Sculptor: draw a freeform of 5 points, press inside the cursor radius near its middle vertex: the contour moves to the cursor circle's edge, new points are inserted by the stated rule, the other marks stand, and the measured area is the new contour's. A second case presses so the cursor circle touches the contour from outside its six screen pixel hit stroke (`page.html:10583-10586`): the push still starts, because the press routes through `onPointerDown` (`page.html:8994`), not only through `bindShape`. A spline case pushes a spline's control points with the same gesture on a non-square aspect, and the other marks on the image keep their labels with no new `/measure` request, and a Ctrl+Z of that push likewise leaves the other marks' labels with no new request. A further case draws the freeform counter-clockwise and pushes it, and a further case pushes after Flip H (`page.html:4216`): both come back as drawn, neither pushed outward, because the client ring is normalised clockwise by signed area before the walk (Scope 2). A further case presses inside the freeform: the boundary is pushed outward and the region grows, never shrunk. A further case saves two marks, then pushes one of them: no new `/measure` request arrives for the other, because the save's `refreshAnnotations` moved the view's baseline record list (Scope 3) | Browser case reading the points and the new label, including the aspect case and the other marks' labels, plus unit tests on the push at minSpacing 1 with client-space inputs only | Moving every vertex, using the single vertex grip `sculptVertex` (`sculpt.ts:17-56`), inserting points closer than minSpacing 1, a push that inserts no points, an arc taken the other way round the circle, an exact 0.25 rad step, a press that starts the mark's move instead of the push, routing only in `bindShape`, a spline push that moves the evaluated ring instead of the control points, a rebuild that re-measures every mark on the image, a counter-clockwise or flipped ring pushed outward, an internal press taking the external arc, a four-crossing push left undetermined, or a save followed by a push that re-measures the other saved mark | Implementation, then integrated browser |
| AC3 (from P3-AC3) | Undo and redo: draw a length, draw a rectangle, move the length's handle, erase the rectangle. Ctrl+Z twice restores the rectangle and the unmoved handle, Ctrl+Shift+Z once re-applies the handle move. The key branch sits after the modal and `typingTarget` guards at `page.html:11384` and `:11385` and before the modifier guard at `:11386` (the extract's 6851, 6852 and 6853 are superseded by these re-measured lines), and does nothing while a modal, a draft, a note input or an in-flight handle move or drag is open. Delete (`:11399-11404`), Remove (`:4311`), recolour, text size (`:10917`), spline control point add and delete and sculpt each push one entry, Load marks over several images is one entry through the batch put, a load whose successor report empties one image while placing marks on another is also one entry, and a refused change pushes none. An undo while a `/measure` reply is in flight drops the late reply and the restored mark shows its own measurement. A further case draws a length, moves its handle, erases it, undoes and moves it again: the first move's late reply, still in flight because an erase aborts only the video requests (`page.html:10803`), is dropped and the mark shows its own measurement. A last case moves the same length twice, erases it and undoes: the rebuilt note takes a fresh id from `nextNote` and its own reply lands first and is correct, then the first move's stale reply, addressed to the erased note's id and revision, cannot match and is dropped. Opening a second folder leaves Ctrl+Z doing nothing and the undo button disabled. Undoing a Load marks restores the marks while the key-image list (`page.html:11305`) stays | Browser case walking the steps with the records and labels read at each, plus the guard cases, the in-flight-reply case, the folder-open case and the key-image read after the undo | A second store, a redo that re-erases, an entry for a refused change, several entries for one Load marks, the modifier guard swallowing the key, an undo running while a draft is open, history that crosses a folder open, a revision restarted for a note not in the view, a counter seeded rebuild that the per-note increment can collide with, a rebuilt note reusing the erased note's id, or an undo that also reverts the key-image list | Implementation, then integrated browser |
| AC4 (from P3-AC4) | The history cap: 51 committed changes hold exactly 50 entries, the oldest dropped, and undo from the top walks the newest 50 | Browser case over 51 changes reading the undo depth, plus a unit test on the cap in `annotation-state.test.ts` where no cap exists today (measured, the module has no cap) | An unbounded history or a cap other than 50 | Implementation, then integrated browser |
| AC5 (from P3-AC5) | The undo record round-trips every page kind with nothing lost: draw an angle, an ETDRS grid, a spline drawn as BSpline and a spline drawn as Cardinal with the spline scale input set to 0.7, each with its control points moved, a livewire with three anchors, a bidirectional read before its `/measure` reply lands, a length read before its reply, a rect drawn from its lower right corner, a mark on an image with no SOP Instance UID and no (0020,0052), and a mark on an image with a SOP Instance UID and no SOP Class UID (`preview.rs:3873-3878` reads the two independently), then undo to empty and redo to full. A further ETDRS case erases a grid placed on an image with row spacing s, shows an image of another series with spacing t and presses Ctrl+Z: the rebuilt rings read against the placement's, drawn from the record's stored `ETDRS ROW SPACING`, not the displayed image's. Every kind comes back with its geometry exactly as drawn (full double points, in drawn order, not the `fround` of `pair()` or a normalised rect, `mark-documents.mjs:149-151` and `:538-539`), its colour, its text size, the spline's control points and type and scale, the livewire's anchors and the ETDRS centre, from the records' trees alone. The record id is the `noteKey`, so `putAnnotation`'s blank-key refusal at `annotation-state.ts:64-65` is never reached. A further case saves the marks, undoes, redoes, then loads the saved document over the page: no duplicate mark appears | Browser case walking the kinds, reading the restored marks, plus a unit test on the record builder and `recordGroupToMark` (`mark-documents.mjs:848`) per kind, covering the builder's own path for every kind in drawn order and full doubles | A kind that comes back degraded, a colour or size lost, spline control points lost, geometry that differs from the drawn points at full precision, a normalised rect or an `fround` point, a pre-reply bidirectional or length or a no-UID mark refused so its history entry is skipped, an image with one UID refused so its mark draws today but is refused by the store, the displayed image's spacing used for another image's grid, a lost `report`, or a second store or sidecar doing the carrying | Implementation, then integrated browser |
| AC6 (from P3-AC6) | Structural-sharing store has a measured peak bound on the changed `putAnnotation`, over 50 snapshots of 4000-point rings across several image records, with the margin fixed before this story's review loop closes (lead ruling 1). No bound is written in this plan. The current store deep-copies the whole list and every undo step per put (`annotation-state.ts:68`, `:80`, `:82-88`) and is the baseline | node --expose-gc scratch harness on the actual changed store, the workload, the measured figure and the margin recorded in the source beside the store and in a permanent test, all existing annotation-state tests (`packages/core/src/annotation-state.test.ts`, five cases at `:61`, `:72`, `:81`, `:93`, `:108`) remain green | Deep-copy every unchanged record, mutable alias, or an unmeasured estimate repeated from F-263's S11 | Open evidence, F-284 implementation |
| AC7 (added, lead ruling 4) | The on-screen undo and redo buttons (`undo-button`, `redo-button`, beside the marks buttons `page.html:998-999`) are each disabled when its stack is empty, enabled after a put or an undo or a redo, undo and redo like the keys, and do nothing while a modal, a draft, a note input or an in-flight handle move or drag is open | Browser case over the empty and non-empty stacks reading each button's disabled state, plus a press during an open draft and a press during a live drag | A button that stays enabled on an empty stack, or a button that undoes into an open draft or a live drag | Implementation, then integrated browser |
| AC8 (added, lead ruling for pass 2 on the absent build) | Without the library build, where `loadLibrary` (`page.html:8700`) and `loadMarksModule` (`page.html:11049`) each resolve to null (`:8703-8704` and `:11050-11054`): a drawn length still draws and measures through today's `addNote` path (`page.html:10130-10152`), and Ctrl+Z, the undo and redo buttons, an eraser click and a sculptor drag each report their named unavailable sentence and change nothing. With the build present, `readFolder` awaits both modules before `beginOpen` (`page.html:5195`), so no commit precedes resolution | Browser case with the build absent: the drawn mark, the key press, both buttons, the eraser and the sculptor, each read for the named sentence and the unchanged notes | A mark refused or failing to draw without the build, undo, redo, the eraser or the sculptor acting without a named sentence, or the absent build stated nowhere | Implementation, then integrated browser |
| SH1 (from SH-AC1) | The remote frame refuses every new control by name on `#remote-state` while `vp.remoteDisplayed` is true (`page.html:1986-1990`), including the undo and redo buttons, and the local image and marks are unchanged | Browser case displaying the remote synthetic instance and triggering each new control, buttons included | A control that draws over the remote canvas, or a refusal that clears the local marks | Integrated browser, after F-202 lands |
| SH2 (from SH-AC2) | No new control opens a device or changes the drawn pipeline: the drawn grey bytes of the synthetic image are identical before and after each new control's placement and removal, and `grep -c "requestAdapter" page.html` stays 0 | The existing readout and aspect browser cases re-run unchanged, plus the grep | A control that re-renders the image through a second path, or a device request from the page | Integrated browser |
| SH3 (from SH-AC3) | Every existing viewer-browser suite passes with its local expectations unchanged, and this story's suite is registered in `bin/ocelli.sh` under `viewer-browser` beside the others (the gate's suite list is at `bin/ocelli.sh:70`) | `bin/ocelli.sh gate viewer-browser`, reading the exit code from the command | A changed local expectation counted as coverage, or an unregistered suite | Integrated browser |
| SH4 (from SH-AC4) | The More matrix F-263 row (`more.html:155`) and the three documents, README, Use and More, name the delivered controls, the undo and redo buttons included, and the named unavailable ones with their reasons, and the sentence carries no story ID | The More snapshot check and a read of the three documents against the implemented behaviour | An overstated row, a row claiming the segmentation or volume classes, or a story ID in product copy | Integration and docs |
| SH5 (from SH-AC5) | The existing S46 workflows still work on the final tree: measurements, region stats, calibration provenance, marks save and load, key images, conformance checks, links, window, presets and corners | The existing suites named under Tests on the final tree | A regression in an unchanged workflow | Integration |

## Approach

The smallest implementation in terms of the transcribed source.

1. **The near function.** One new exported function in
   `packages/core/src/sculpt.ts` beside `eraseNearest`, following that
   function's refusal style (`sculpt.ts:62-96`): finite inputs, a positive
   radius, and a boolean per mark. Point marks compare the point distance,
   segment kinds compare each segment's distance, rect compares its four
   edges, contour, spline and livewire compare the drawn polygon path
   (`shapeTag`, `page.html:10427-10434`, the polygon branch at `:10428`),
   and circle and ellipse compare
   the analytic distance to the ellipse outline in client space, which the
   fixture hand-computes. The page maps the four image-space corners and
   the ellipse's image-space axes through `imageToClient`
   (`page.html:9685-9696`), which rotates by `vp.rotation`
   (`:9692-9694`), before the near test runs. No pixel is read and no
   annotation is edited,
   per the module's header (`sculpt.ts:1-7`).
2. **The push.** One new exported function beside `sculptVertex`
   (`sculpt.ts:17-56`) that applies the reference's rule as Scope 2 states
   it: the client ring normalised clockwise by signed area before the walk (this plan's departure, What the specification does not cover)
   and the result reversed back, `external` decided per press by
   containment (`SculptorTool.js:376-386`), several crossings paired by
   angle and merged (`SculptorTool.js:235-271`), an equal-angle push a
   no-op that commits nothing, the ring walked, the vertices inside the
   circle are removed and
   replaced by the arc samples between the entry and exit angles
   (`SculptorTool.js:126-133`, `:219-233`), and any point closer than the
   supplied `minSpacing` client px to its predecessor is dropped, this
   plan's own
   floor. All arguments are client CSS px: the page maps the ring through
   `imageToClient` (`page.html:9685-9696`), calls the push with the
   circle's client centre and radius, maps the result back through
   `clientToImage` (`page.html:9667`) and calls the existing `remeasure`
   (`page.html:10170`). A spline push moves the control
   points, which are the note's own `points` (`page.html:9367`). Rejected
   alternative: reusing `sculptVertex` in a loop, which moves one vertex per
   call and cannot insert points, and is rejected by AC2's wrong-implementation
   column.
3. **The store.** `putAnnotation` keeps its documented contract
   (`docs/lld/public-api.md:375`, the blank-key and refused-tree refusals at
   `annotation-state.ts:64-71`) and keeps the one `contentTree` validation
   copy of the incoming tree (`:67`), which becomes the stored record. The
   two whole-store `copyList` passes (`:68` and `:80`) and the per-undo-step
   copies (`:82-88`) are replaced by structural sharing: records are
   immutable by the documented contract (`use.html:977`), so unchanged
   records are shared by identity and only the changed record is copied.
   Stored records are frozen, with a unit case that writes to a returned
   record and shows undo still restores the original (lead ruling on
   immutability). `undoAnnotation` and `redoAnnotation` (`:116-175`) share
   the same way, and the new `removeAnnotation` and batch put
   `putAnnotations` share unchanged records too. The cap of 50 drops the
   oldest entry on push (N13), matching the
   reference's ring (`historyMemo/index.js:8`). Rejected alternative: a
   mutable store with in-place records, which breaks the immutability
   sentence the page publishes and the AC5 wrong-implementation column's
   "second store".
4. **The record builder.** Beside `markToGroup` and `groupToMark` in
   `examples/folder-viewer/src/mark-documents.mjs`, its own group path for
   every kind, writing the drawn points in drawn order at full double
   precision and never reading `mark.result`, reusing only `markToGroup`'s
   concept codes and tracking items (`mark-documents.mjs:360-363`) and
   appending the `99OCELLI` items, omitting the
   IMAGE child when either UID is empty (`sr.ts:203-206`). The rebuild reads
   them through `recordGroupToMark` (`:848`), a separate function beside
   `groupToMark` (`:587`).
   The save path
   (`:737-760`) keeps calling the bare `markToGroup`, the only caller, so
   the document is byte-shaped as phase 1 delivered. Rejected
   alternative: building the record's standard part with `markToGroup`,
   rejected by the pass 2 ruling on the record builder and by AC5's
   exact-restoration wording, and a page-local
   JSON sidecar of colour and size, rejected by AC5's wrong-implementation
   column and D6.
5. **The page.** One `AnnotationState` becomes the history carrier and the
   `notes` Map (`page.html:1506`) stays as the derived view the ink reads,
   rebuilt from the store only on a put, an undo or a redo, with the
   per-image key resolution and the structural baseline of Scope item 3. `addNote` (`:10130`),
   `deleteSelected` (`:10796`) and the edit paths are rebuilt as puts.
   Save marks (`page.html:4312`) writes the document through the bare
   `markToGroup` and then applies `refreshAnnotations(state, puts)`
   (`page.html:11207-11208`), and `readFolder` (`page.html:5169`) awaits
   both modules (`page.html:8700` and `:11049`) before `beginOpen`
   (`page.html:5195`) and resets the store where it clears `notes`
   (`page.html:5176`).
   `nextNote` (`:1574`) and `newUid` (`:11041`) stay the id and tracking
   sources. The two buttons
   join the toolbar as `tool-eraser` and `tool-sculpt` beside the phase 1
   buttons (`page.html:851-872`), their kinds join `DRAW` (`:1130`), the
   undo and redo buttons join the marks row (`:998-999`) as `undo-button`
   and `redo-button`, and the
   key branch lands in `onKey` between `:11385` and `:11386`. The
   eraser's and sculptor's presses are routed in `onPointerDown`
   (`page.html:8994`) before the generic `drag` it starts (`:9019-9023`)
   and in `bindShape`'s pointerdown (`:10577`) before the select-and-move. Refusals on a
   remote frame go through the existing `remoteOwns` checks the other
   controls use.
6. **The suite and the gate.** A new browser suite beside the existing ones
   in `examples/folder-viewer/tests/browser/`, registered in
   `bin/ocelli.sh`'s `viewer-browser` list (`bin/ocelli.sh:70`).

## Dependencies, write ownership and resources

- Declared: F-263 (phase 1 delivered the ROI kinds and the sentences,
  `more.html:155`, done at `docs/sprints/BACKLOG.md:451`) and F-095 (the
  store, `packages/core/src/index.ts:244-250`, done at
  `docs/sprints/BACKLOG.md:293`).
- Source-level: `recordGroupToMark` and the record builder live with
  `markToGroup` in `mark-documents.mjs`, which the save path (`:737-760`)
  and the Load marks path (`:840`, `:871`, `:975`) also write. Those are
  this story's files, so no other story may hold a concurrent writer there
  during this one.
- F-283 is a sibling S49 story that also writes `page.html` (rotation,
  magnify, intersection, grid). The merge points of F-263's S7 apply:
  `onKey` (`page.html:11331`), `renderInk` (`:10326`) and `pointReadout`
  (`:9699`), all re-measured. F-202 is in progress and owns the remote
  refusal set the new controls join (`page.html:1986-1990`).
- F-264 depends on this story's undo delivery (`docs/sprints/BACKLOG.md:452`,
  "F-264 depends on the phase 3 undo delivery", `AS_BUILT.md:6374`).
- Safe order: sculpt.ts first, then annotation-state.ts, then
  mark-documents.mjs, then page.html, then the suite and the gate entry.
  No shader, wasm or device resource is touched, so there is no GPU or
  browser exclusivity beyond the existing browser suites.

## Verification and evidence reuse

- `npm run test` for the store and sculptor cases (the extract's phase 3
  verification, line 85): the cap, the sharing and the freeze, the batch
  put, `removeAnnotation` and `refreshAnnotations`, the near function's
  segment, rect-edge,
  polygon and analytic-ellipse cases, and the push at `minSpacing = 1`
  with client-space inputs only, the reversed-ring, internal-press,
  four-crossing and equal-angle fixtures included, the non-square aspect
  conversion running in the browser suite (AC2).
- The folder-viewer Rust checks that cover `mark-documents.mjs`'s
  neighbours: `cargo test -p ocelli-folder-viewer` equivalents through
  `bin/ocelli.sh test` for the affected test files, including
  `examples/folder-viewer/tests/preview.rs`'s sentence pins after the new
  sentences are added.
- The new browser suite, registered under `viewer-browser` (`bin/ocelli.sh:70`),
  run through `bin/ocelli.sh gate viewer-browser`, exit code read from the
  command.
- AC6 is open evidence. The scratch `node --expose-gc` harness runs on the
  actual changed store, the workload, the measured figure and the margin
  are recorded in the source beside the store and in a permanent test, and
  the bound is fixed before this story's review loop closes (lead ruling
  1). The harness needs no idle host, so it is not part of the
  end-of-sprint measurement batch.
- What invalidates evidence: any re-ordering of `onKey`'s guards
  (`page.html:11384-11386`) invalidates AC3's placement observation, and
  F-202's landing changes the remote refusal set SH1 joins. The stored
  baseline for AC6 is today's store at `annotation-state.ts:58-94`, so any
  upstream change to that file before measurement re-baselines the row.

## Boundary and tier

- wasm-bindgen: not touched
- Pixels across the boundary: no
- Render-loop allocation: none new. The store's copies happen on user
  commits, not per frame, the `notes` view the ink reads is rebuilt only on
  a put, undo or redo, and the ink redraw stays the existing `renderInk`
  (`page.html:10326`). The changed store allocates one copy of the changed
  record per commit, pre-sized by the ring geometry the page already holds.
- unsafe: none
- Tier A (WebGPU): full. The controls are page JavaScript in `page.html`
  over the held frame and the SVG ink layer, they resolve no adapter and
  touch no shader. The drawn image is unchanged by construction, observed
  by SH2.
- Tier B (WebGL2): full. The same controls on the same page path, no second
  implementation, the drawn image likewise unchanged.
- Tier C (CPU): full. The controls run as page JavaScript in the browser
  over held frames and SVG ink and resolve no adapter, the same answer on
  every tier, per F-263 phase 1's declared answer
  (`docs/lld/feature-availability.md:207-210`)
  which this story repeats. The store and the geometry functions are pure
  TypeScript with no tier dependency, and the native process still computes
  the measurements through `remeasure`.

## Tests

| Category | What it proves | Where |
|----------|----------------|-------|
| fixture | The per-kind near function's point, segment, four-segment rect, polygon-path and analytic-ellipse cases, with hand-computed distances inside and outside the 10 client CSS px radius, plus a rect at a non-quadrant rotation whose corners are mapped by hand, with hand-computed distances | `packages/core/src/sculpt.test.ts` (exists, `sculpt.test.ts:3` imports the module today) |
| fixture | The push's ring at `minSpacing = 1`, hand-computed under the rule Scope 2 states: circle centre (0, 0) and radius 10 client px, a closed ring (-20, 5), (0, 5), (20, 5), (20, 30), (-20, 30), signed area +1000, the cursor outside the contour. The edge angles come from the crossing segments' midpoints (-10, 5) and (10, 5): a0 = atan2(5, -10) = 2.677945 rad, ae = atan2(5, 10) = 0.463648 rad, external and closed takes that ae, count = ceil(2.214297 / 0.25) = 9 and the step is -0.246033 rad, giving the ten samples (-8.9443, 4.4721), (-7.5857, 6.5159), (-5.7703, 8.1673), (-3.6073, 9.3267), (-1.2271, 9.9244), (1.2271, 9.9244), (3.6073, 9.3267), (5.7703, 8.1673), (7.5857, 6.5159), (8.9443, 4.4721), with (0, 5) removed and no pair dropped. A second case is the same ring reversed, (-20, 30), (20, 30), (20, 5), (0, 5), (-20, 5), signed area -1000: normalised clockwise before the walk, its result is the same ten samples in reverse order ahead of the same four kept corners, and without the normalisation the walk takes `aeAlt` = -3.605240, count 17, over the cursor's far side. A third case presses inside: ring (20, 5), (0, 5), (-20, 5), (-20, -30), (20, -30), signed area +1400, centre (0, 0) inside, so the press is internal and `ae` stays the increasing arc: a0 = 0.463648, ae = 2.677945, count 9, ten samples (8.9443, 4.4721), (7.5857, 6.5159), (5.7703, 8.1673), (3.6073, 9.3267), (1.2271, 9.9244), (-1.2271, 9.9244), (-3.6073, 9.3267), (-5.7703, 8.1673), (-7.5857, 6.5159), (-8.9443, 4.4721), outside the region. A fourth case crosses four times: ring (-30, -30), (30, -30), (8, 0), (30, 30), (-30, 30), (-8, 0), signed area +2280, circle centre (0, 0) and radius 15, press inside: the crossing midpoints (19, -15), (19, 15), (-19, 15) and (-19, -15) sit at angles -0.668289, 0.668289, 2.473303 and -2.473303, `findNext` pairs them into two selections and the sort and merge join them into one, and the result keeps all four corners and replaces the two neck vertices (8, 0) and (-8, 0) with a right arc from 5.614896 to 6.951475 and a left arc from 2.473303 to 3.809882, count 6 each, through (15, 0) and (-15, 0), 18 points. A fifth case has equal angles: ring (7, 9), (9, -1), (4, -6), (4, 10), (4, 30), (-30, 30), (-30, -30), (30, -30), (30, 9), circle centre (0, 0) and radius 10, press inside: the crossing midpoints (8, 4) and (4, 2) both sit at angle 0.463648, count is 0, and the push returns the ring unchanged and commits nothing. The arc taken the other way round the circle gives count 17 and a different ring, and an exact 0.25 rad step gives a second sample of (-7.5598, 6.5460) and ends at (7.7886, 6.2719), short of the exit. Plus the refusal cases, with client-space inputs only, since the client-to-image conversion is the page's `clientToImage` (`page.html:9667`), which `packages/core` cannot import | `packages/core/src/sculpt.test.ts` |
| unit | The cap of 50, the redo discard on put, the refusal cases, the structural sharing (an unchanged record object is the same object after a put), the frozen record (a write to a returned record does not change what undo restores), the batch put with puts and removals together as one entry, `removeAnnotation`, and `refreshAnnotations` (the undo depth unchanged, redo unchanged, a refused tree returning null and writing nothing) | `packages/core/src/annotation-state.test.ts` (five cases today, `:61`, `:72`, `:81`, `:93`, `:108`) |
| fixture | The record builder and `recordGroupToMark` round-trip every kind, per kind one row, including colour, size, spline control points, type and scale, livewire anchors, the ETDRS centre with the radii from the constants at `marks.ts:41-43`, and the stored `ETDRS ROW SPACING` NUM read back for the rebuild, the builder's own path for every kind, the drawn-order and full-double assertions on a rect drawn bottom right to top left, and the rebuild's tracking-UID group comparison (a group matched to its note by tracking UID, a structurally changed group rebuilding its note and an unchanged one not, with two structurally equal groups that are different objects comparing equal) | `examples/folder-viewer/src/mark-documents.test.ts` (imports both converters today, `mark-documents.test.ts:11-12`) |
| browser | AC1 to AC8 and SH1 to SH4 as rows | The new suite in `examples/folder-viewer/tests/browser/` |
| regression | SH5's existing suites | The existing suites named under Tests |

The near and push fixtures are client-space geometry with hand-computed
values. No DICOM arithmetic is involved in them, so there is no DICOM section
to cite, and the record builder's fixtures cite PS3.16 TID 1410 and TID 1501
extensibility through F-263's D6 citations. This satisfies HLD 22's rule for
hand-computed fixtures (`docs/hld/22-testing-and-tolerance.md:22`, "Hand-computed
fixtures citing the DICOM section") where a DICOM section applies.

## Parity surface covered

`docs/hld/B-parity-surface.md:25` counts "26 annotation" tool classes in its
Tool classes row. The surface's table names no AnnotationEraserTool,
SculptorTool or history memo row individually, so the rows this story can
establish are the tool-class counts only, through the three controls landing
in the showcase. The observations this story establishes: the eraser's
10 client px proximity against `AnnotationEraserTool.js:38`, with the history
grouping a named departure from the per-annotation memo at `:46` and the
ungrouped push at `AnnotationTool.js:299`, the sculptor's cursor radius against
`CircleSculptCursor.js:25-26` and `:31-37`, its arc samples against
`SculptorTool.js:229-233`, its direction rule against `:223-227`, its
per-press containment against `:376-386` and its crossing pairing against
`:235-271`, with the `minSpacing = 1` drop a named addition the
reference never reads (`CircleSculptCursor.js:39-40`, `SculptorTool.js:310`
uncalled), and the 50-entry redo-clearing history against
`historyMemo/index.js:8` and `:125`. What remains unavailable here: the
surface header says it was measured from 5.8.9 (`B-parity-surface.md:20`)
while the installed floor is 5.8.2 (measured at both package.json files), so
any 5.8.9-only behaviour is out of scope by the floor ruling, and no oracle
row covers page-level undo.

## Deviations

none. The lead rulings of 2026-11-23 settle the open questions in the plan's
favour: the grouping keeps the page's per-image key (ruling 2), the point
pairs stay and `contentTree`'s contract is not widened (ruling 3), the eraser
groups one gesture into one undo step and the sculptor keeps its own
insertion floor, both named departures from 5.8.2 under "What the
specification does not cover". AC6's bound is fixed before the review loop
closes (ruling 1). The pass 2 rulings of 2026-11-24 add no departure from a
written ruling: the record builder writes every kind's geometry itself, the
push runs in client pixels with the reference's arc sampling, whose step is
at most 0.25 rad, and the plan's own `minSpacing` drop, the store resets at a
folder open, the
revision counter never resets, and the absent-build behaviour keeps
today's drawing. The pass 4 rulings of 2026-11-24 add none either: the
per-press internal and external branches and the crossing pairing are
the reference's own rule (`SculptorTool.js:223-227`, `:235-271`). The
per-push winding normalisation is a stated departure, recorded under "What
the specification does not cover": 5.8.2 normalises a contour only when it
is stored (`updateContourPolyline`) and its sculptor never normalises, so
after Flip H 5.8.2 pushes a stored contour outward while this plan indents
it. The equal-angle no-op
replaces the reference's `0 / 0` step division (`SculptorTool.js:231`)
with a push that commits nothing. No departure from a written F-263
ruling is taken, so no
row is added to `docs/hld/DEVIATIONS.md`.

## LLD impact

- `docs/lld/public-api.md`: the F-095 paragraph (line 375) gains the cap,
  the structural sharing, the freeze, `removeAnnotation`, the batch put and
  `refreshAnnotations`,
  the F-093 paragraph (line 371) gains the near and
  push functions, and the F-263 paragraph (line 331) area gains the record
  builder.
- `docs/lld/feature-availability.md`: the paragraph at line 207 gains the
  eraser, sculptor and undo availability sentence with the remote refusal.
- `docs/lld/geometry.md` is not touched, the near and push geometry is
  client-space page behaviour.

## User-facing documentation impact

- `examples/folder-viewer/src/more.html:155`, the F-263 row, names "the
  eraser, the sculptor and visible undo still need controls" today. The row
  moves the three to delivered, and the unavailable column keeps the
  segmentation and volume refusals. Checked by SH4.
- `examples/folder-viewer/src/use.html` documents the store contract at
  `:977-987`, which grows the cap and the sharing sentence.
- `README.md` lists the viewer's controls where the phase 1 tools are named.
- The page's own sentences: the tool sentences dict (opens at
  `page.html:1225`, its tool entries run `:1231-1246`) gains the eraser and
  sculptor entries and the undo and redo buttons' entries. The marks panel
  sentence at `:996` stays
  truthful because the document does not gain the local items.

## Open questions

All four questions below are settled by the lead rulings at the end of this
plan. They are kept so the reasoning stays readable, with the settled answer
stated on each.

1. **AC6's bound, owner and method.** Affected AC: AC6. Settled by lead
   ruling 1: the F-284 implementer measures peak on the actual changed store
   with a scratch `node --expose-gc` harness over 50 snapshots of
   4000-point rings across several image records, records the workload, the
   measured figure and the margin in the source beside the store and in a
   permanent test, and fixes the bound before this story's review loop
   closes, all existing annotation-state tests green. The harness needs no
   idle host.
2. **Marks of images that share a frame of reference.** Affected ACs: AC3
   and AC5. Settled by lead ruling 2: the page's per-image key through
   `noteKey` (`page.html:5665-5668`) is kept for grouping, the
   (0020,0052) UID stays the stored frame of reference, and the per-image
   lookup is the page's own index over `state.records` by record id, not
   `annotationsForFrame` (`annotation-state.ts:97-113`), which matches on
   `frameOfReference` exactly (`:103`) and would group images that share a
   UID. Grouping marks across images that share a UID is not in this story.
3. **Flat SCOORD points versus `contentTree`.** Affected AC: AC6. Settled
   by lead ruling 3: decision D13 makes the annotation type an SR content
   tree, so `contentTree`'s contract is not widened and point pairs stay.
   The F-263 ownership note's flat-points instruction (extract lines
   176-184) is not applied to record trees, because `contentTree` refuses a
   SCOORD point array whose length is not the graphic's width
   (`packages/core/src/sr.ts:108-127`, the check at `:118`). Identity
   sharing carries the AC6 bound. If the measurement shows the pairs still
   dominate after sharing, that is a finding for review, not a licence to
   change the contract here.
4. **What "visible" undo and redo means.** Affected ACs: AC3, AC7 and SH4.
   Settled by lead ruling 4: on-screen undo and redo buttons beside the
   marks buttons (`page.html:998-999`), ids `undo-button` and `redo-button`,
   each disabled when its stack is empty, in addition to the key bindings.

## Lead rulings on the open questions, 2026-11-23

The S49 design round asked the operator only cross-sprint questions. These
four are settled locally as routine design choices, recorded here so the
implementation and the review read one answer.

1. **AC6's bound.** The implementer measures the peak on the changed store
   with the scratch `node --expose-gc` harness this plan names, records the
   workload, the measured figure and the chosen margin in the source beside
   the store and in a permanent test, and the bound is fixed before this
   story's review loop closes rather than before approval. The harness needs
   no idle host, so it is not part of the end-of-sprint measurement batch.
   No number is written here.
2. **Grouping.** The page's per-image key through `noteKey` is kept for
   grouping. The Frame of Reference UID stays the stored frame of reference.
   Grouping marks across images that share a UID is not in this story.
3. **Point storage.** Decision D13 makes the annotation type an SR content
   tree, so `contentTree`'s contract is not widened. Identity sharing of
   unchanged records carries the AC6 bound and point pairs stay. If the
   measurement shows the pairs still dominate after sharing, that is a
   finding for review, not a licence to change the contract here.
4. **Visible undo and redo.** On-screen undo and redo buttons beside the
   marks buttons, each disabled when its stack is empty, in addition to the
   key bindings.

## Lead rulings for design pass 1, 2026-11-23

`.claude/reviews/F-284-design-pass-1.md` found design gaps the fix round
closes. These rulings settle the choices it needs, and each is carried into
the body and the acceptance inventory.

- **Store model (D3).** One record per image, whose tree is a container
  holding one group per mark. Every mark change, delete, erase and sculpt is
  a put of that image's record. A change that touches several images, such
  as Load marks, uses a new batch put that commits all its records as one
  history entry. A `removeAnnotation` is added for an image whose last mark
  goes.
- **Eraser grouping (D1).** One erase gesture is one undo step, as the
  carried F-263 wording says. This is a stated departure from cornerstone
  3D 5.8.2, which records one entry per erased annotation, with that
  evidence in "What the specification does not cover".
- **Sculptor (D2).** The cursor radius follows cornerstone 3D 5.8.2's rule,
  the smaller of the element's client width and height over 24, shrinking
  near the contour as its `CircleSculptCursor.js` does, cited by line. The
  `minSpacing` floor is this plan's own decision. Sculpting applies to
  freehand marks and spline control points, with the spline push moving the
  control points, converted from client space to image space by the page's
  existing mapping, with a non-square aspect fixture.
- **Records for every kind (D4).** The record builder has its own path for
  kinds `markToGroup` refuses, needs no measurement reply, and leaves out
  the image reference when there is no SOP Instance UID.
- **Precision (S5).** Records keep full-precision points, so AC5 asserts
  exact restoration.
- **Immutability (S6).** Stored records are frozen, with a unit case.
- **Geometry location (S7).** The near test and the push live in
  `packages/core`, as F-093's did, because no Rust provider exists for page
  mark geometry, and areas and lengths are still computed in Rust through
  `remeasure`.
- **Keys (N4).** Undo and redo follow the page's existing platform rule for
  the modifier.

## Lead rulings for design pass 2, 2026-11-24

`.claude/reviews/F-284-design-pass-2.md` settles on these choices, each
carried into the body and the acceptance inventory.

- **Spline type (P2-D5).** No spline type control is added. AC5 draws a
  BSpline and a Cardinal spline, and AC3 drops the type-change put.
- **Without the library build (P2-D6).** Marks still draw and keep today's
  behaviour. Undo, redo, the eraser and the sculptor report unavailable with
  a named sentence until both modules resolve. A commit made before they
  resolve is not in history, and the plan says so.
- **Revisions (P2-D10).** One page-wide revision counter that never resets,
  so a rebuilt note can never match a reply addressed to an earlier shape.
- **Record builder (P2-D4).** The record builder writes every kind's
  geometry itself, in drawn order and full doubles, with no `mark.result`.
  Only the save path calls `markToGroup`.
- **Push space (P2-D3).** The sculptor push runs in client pixels through
  `imageToClient` and maps back with `clientToImage`, and its insertion rule
  is stated in the plan. The aspect case runs in the browser suite.
- **Folder change (P2-D7).** The store resets where `readFolder` clears
  `notes`.

## Lead rulings for design pass 3, 2026-11-24

From `.claude/reviews/F-284-design-pass-3.md`, carried into the body and
the acceptance inventory.

- **Revisions and ids (P3-D5).** Every revision, `remeasure`'s included,
  comes from the one page-wide counter, and a rebuilt note always takes a
  fresh id from `nextNote`. AC3 gains the draw, move, move, erase, undo case.
- **Save refresh (P3-D3, P3-S2).** A new `refreshAnnotations(state, puts)`
  replaces records without touching undo or redo, with a unit row and an LLD
  line. Save stops writing `fround` points into the notes.
- **ETDRS spacing (P3-D7).** The placement's row spacing is stored in the
  record as a `99OCELLI` NUM, and the rebuild reads it, never the displayed
  image's facts.
- **Module load (P3-S1).** Both modules are awaited before `beginOpen`, with
  a generation check.
- **Sculptor (P3-D2).** The push follows cornerstone3D 5.8.2's rule exactly,
  as the review quotes it, with its worked example in the fixture row.

## Lead rulings for design pass 4, 2026-11-24

From `.claude/reviews/F-284-design-pass-4.md`, carried into Scope 2, the
fixture row, the state table and AC2. cornerstone3D 5.8.2 is the floor, so
the sculptor follows its rule where the review found the plan short of it.

- **Orientation (P4-D1).** The client ring is normalised clockwise before
  the push, by its signed area, as the reference stores every closed
  contour, and the result is mapped back to the note's drawn order. AC2
  gains a counter-clockwise ring and a push after Flip H.
- **Inside or outside (P4-D2).** Each press decides internal or external
  with the reference's containment test, and both arc branches are
  implemented, with an internal fixture.
- **Several crossings (P4-S2).** Crossings are paired by angle and merged as
  the reference does, with a four-crossing fixture.
- **Equal angles (P4-N1).** When the entry and exit angles are equal the push
  is a no-op and commits nothing.
- **Baseline (P4-S1).** The structural baseline is the group with the same
  tracking UID in the record list the view was last derived from, moved on
  every put, batch put, remove, refresh, undo, redo and folder reset.

## Lead rulings for implementation slice A2, 2026-11-25

- **The every-selection-skipped no-op is tested through a seam, not a
  ring.** None of the five hand-computed rings in the Tests fixture row
  leaves two selections unmerged, so a stubbed signed area alone cannot
  reach the branch. The push exposes an internal seam in `sculpt.ts` that
  takes the selections directly, not exported from `packages/core/src/index.ts`,
  and the test drives two selections whose results both have negative signed
  area through it and asserts the ring is unchanged. No new ring is derived.
- **The fixture row is the only source of expected values.** Where a
  computed value disagrees with the row, the case records the disagreement
  and stops. The implementer never derives a replacement ring or arc.
- **The reference is read for the walk.** The push follows
  `SculptorTool.js` at the lines Scope 2 cites, read from the oracle's
  pinned `@cornerstonejs/tools` 5.8.2 under `tools/oracle/node_modules`
  (MIT, in bounds), with this plan's departures applied.

## Lead rulings for the eraser, slice A2a review pass 1, 2026-11-25

Cornerstone 5.8.2 is the floor, so where Scope 1 reads narrower than the
reference the reference wins, and where the reference and the drawn
geometry disagree the drawn geometry wins.

- **Ellipse.** Near is the analytic distance from the click to the drawn
  outline, the closest point on the ellipse, within the eraser radius. The
  gap along the ray from the centre is not that distance and is refused.
- **Circle.** The circle takes the ellipse rule with its drawn semi-axes in
  client px, so a circle drawn as an ellipse before the reply lands, or under
  a display aspect that differs from the spacing ratio, is judged by what is
  drawn.
- **Height.** Near is measured to the three drawn bracket segments the page
  draws, not to the undrawn segment between the two points.
- **ETDRS.** Near is within the eraser radius of any drawn ring or spoke, or
  within 10 px of the grid's centre, the reference's rule.
- **Text.** Near is the anchor or inside the label's drawn bounding box,
  which the page measures and passes in, because `packages/core` cannot
  measure text.

## Lead rulings for the sculptor push, slice A2b review pass 1, 2026-11-25

- **The wrap crossing keeps the reference's index.** A crossing found at the
  ring's wrap records `index: i`, as `SculptorTool.js` does, not `i % length`.
  This plan states no departure there, and the reviewer measured the modulo
  form changing 378 of 200 000 star-ring pushes into different rings.
- **Containment counts the closing edge, a stated departure.** The reference's
  `containsPoint(..., {closed: true})` never tests the closing edge, so it
  calls the Tests row's third ring's press external and pushes over the far
  side. This plan counts the closing edge, which is the correct containment
  of a closed ring and the reading the third fixture case requires. It is a
  departure because it is measurably better: the reference's answer moves
  the boundary away from the cursor on a press inside the region.
- **Equality follows the reference.** Angle and point equality use the
  reference's `isEqual` tolerance of 1e-5, not exact equality.
- **The minSpacing drop's closing pair follows the reference.** Whether the
  last point is compared with the first is whatever `SculptorTool.js` does,
  read from the pinned 5.8.2 source and stated in the comment.
- **`sculptPush` is public surface in this slice.** It is exported from
  `packages/core/src/index.ts`, entered in `index.test.ts`'s census and
  documented in `docs/lld/public-api.md`, as `markNearGeometry` was. Its
  internal seams stay out of `index.ts`.

## Lead rulings for the sculptor push, slice A2b review pass 2, 2026-11-25

- **Correction to pass 1's equality ruling.** The reference's only `isEqual`
  call compares a point length with zero (`SculptorTool.js:217`), so point
  equality uses 1e-5 as the reference does. The reference compares the entry
  and exit angles exactly. This plan departs there: entry and exit angles
  whose gap, measured modulo 2 pi so a gap wrapping across 0 and 2 pi
  counts, is at most 1e-5 rad are equal and the push is a no-op. The
  departure is measurably better: under exact equality, moving one vertex of
  the Tests row's fifth ring by 1e-6 px opens a 5e-8 rad gap and the push
  laps the whole cursor into a 34-point ring instead of returning the ring
  unchanged.
- **Scope 2's `!containsPoint` wording** is superseded by pass 1's
  containment ruling, which counts the closing edge.

## Lead ruling for the sculptor push, slice A2b review pass 3, 2026-11-25

- **A push that would leave fewer than three points returns null.** A closed
  contour of fewer than three points has no area, so the page could not
  remeasure it. The reference returns such a ring, so this is a stated
  departure: the push is refused, the ring is unchanged and no entry is
  committed, the same outcome as the other null cases.

## Lead rulings after slice B review pass 1, 2026-11-27

- **D4, the module await and the two suites it breaks.** The folder open
  still awaits the library and the marks module, as this plan requires,
  because a history that starts before its builder is loaded cannot be
  rebuilt. The two observations that held the lazy import, the pending
  saves row of `marks.mjs` and the aborted row of `conformance.mjs`, now
  hold the request the new flow actually makes at the moment they observe:
  the save's own write for the pending saves row, and the library import at
  folder open for the aborted row. Each keeps what it proved before, a
  pending save is visible and an abandoned open leaves no half state. Every
  `await` in both suites that waits for a request or a page state is
  bounded by a timeout that fails by name, so a missing request is a red
  row and never a hang. Neither suite's expectation is weakened to pass.
- **S7, a sculpt far from every mark.** This plan's rule stands: a drag that
  starts with no freehand or spline within the radius does nothing.
  cornerstone3D 5.8.2 takes the nearest mark at any distance, so a stray
  drag across empty image reshapes a distant contour, which is the quietly
  wrong edit this project avoids. The More row names this as a deliberate
  difference from the reference, with that reason.

## Lead rulings after slice B review pass 2, 2026-11-28

- **D1, the two S46 observations.** Each observation exists to prove a
  guard against a late result. Where the new flow still has an async step
  inside the window the observation names, between the Save press and the
  write in `marks.mjs`, or between an open and its check hand-off in
  `conformance.mjs`, the row holds that step and asserts the guard, so
  deleting `saveMarks`' generation guard, or turning the pump's
  left-generation `continue` into `break`, goes red. Where no async step
  remains, the window no longer exists: the row is retired, the guard it
  watched is kept only if another path reaches it, and the suite's header
  records which observation was retired and why. No row asserts a shape
  that would pass with the guard removed.
- **S5, a push outside the picture.** The sculptor keeps the contour inside
  the image: every pushed point is clamped to the image extent, columns 0
  to the column count and rows 0 to the row count, so the area label
  measures only image. A contour drawn wholly inside the picture never
  gains a point outside it.

## Lead rulings after slice B review pass 3, 2026-11-28

- **D1, where the clamp lives.** The clamp is part of the sculptor rule, so
  it moves into `packages/core/src/sculpt.ts`: `sculptPush` takes the image
  extent and clamps each pushed point before its point-spacing pass, so no
  two returned points sit under the spacing limit. Whether a push is
  external or internal is decided once, at the press, and kept for the
  drag, as the radius already is, so a boundary clamped on the image edge
  never turns an outward drag into a bite back into the region. The page
  calls the rule and clamps nothing itself.
- **S1, a spline at the edge.** The clamp holds a spline's control points
  inside the image. The evaluated curve between them can still cross the
  edge, so README, use.html and more.html say the area label measures the
  image for a freehand contour, and for a spline the controls stay inside
  the image while the curve between them may leave it.
- **S2, the retired hand-off.** A guard no path reaches is removed with its
  comment, as `saveMarks`' was, rather than kept beside a retired row.

## Lead rulings after slice B review pass 4

- **D1.** `docs/lld/public-api.md` describes the current `sculptPush`, its required side and extent, `sculptExternal` and `SculptExtent`, the clamp-then-space order and the refusal of a non-finite or crossed extent, with F-284 in its F-IDs line and its Last updated bumped.
- **D2.** A sculpt drag holds the view, as a move drag does. The wheel's `held` and the Ctrl+wheel zoom guard include `sculpt`, so the extent captured at the press stays the image's extent for the whole drag. A browser row zooms and pans mid-drag and asserts the view did not change and no point leaves the image.
- **S1.** `sculptPush`'s side and extent are required. The containment fallback is removed, and the existing rows pass the side `sculptExternal` gives for their press.
- **S2.** The notch guard's comment says the bound is measured on the named drag, with the measured dip, not derived from the rule.
- **N1.** The check pump's reliance on a null entry arriving only with a left generation is stated where it is relied on. **N2.** The clamp's comment says the edge holds to the float rounding of the client round trip.

## Lead rulings after slice B review pass 5

- **D1.** A held sculpt holds the view and the image for every input, not only the wheel. One guard near the top of `onKey` refuses every key that changes the view, the image, the cell or the mark set while a sculpt is held, so the slice step, Space, zoom, reset, rotation, flips and the layout keys do nothing until the drag ends. Browser rows press `-` and ArrowDown mid-sculpt and assert that the view and the shown image are unchanged and that no point leaves the image.
- **D2.** The hold row's ring sits against the image edge and its wheels zoom out, as its comment says, so its "no point leaves the picture" check fails if the view moves.
- **S1.** A two-cell row proves the wheel's `held` set includes `sculpt`, red with it removed.
- **N1.** public-api.md names `sculptExternal`'s refusal of a non-finite ring point. **N2.** The edge-rounding comment gives the measured excess in image px. **N3.** The refusal rows' comment says the side is not read before the refusal.

## Lead rulings after slice B review pass 6

- **D1.** A held sculpt owns the pointer. `activateUnder` refuses to change the active cell while a sculpt is held, as it does for a drag, a move and a grip, and `sculptBegin` refuses while a sculpt is held, so a second pointer neither moves the active cell nor replaces the drag. A browser row presses a second pointer on the other cell mid-sculpt and asserts the active cell, the held drag and the first mark's history entry are unchanged.
- **S1.** A sculpt ends on `lostpointercapture` and on `pointercancel` as on `pointerup`, committing what was pushed with its one history entry, so the keyboard is never left held. A row releases capture without a pointerup and asserts the drag ended and a key acts again.
- **N1.** The hold row's comment says the key guard covers a held sculpt.

## Lead ruling after slice B review pass 7

- **D1.** `onPointerDown` refuses every press while a sculpt is held, near its top, so no second pointer starts a pan, zoom, window or any other drag under the held sculpt, whatever its button or modifier. A hold row presses a second pointer on the sculpt's own cell with Ctrl held and with button 2 and asserts that no drag starts, the view is unchanged and no point leaves the image.

## Lead ruling after slice B review pass 8

- **D1.** `beginGrip` refuses while a sculpt is held, before it stops propagation, and `sculptBegin` refuses while a grip, a move or a drag is held, so no two edits of a mark run at once. A hold row touches a handle of the selected ring during a held sculpt and asserts that no grip starts, the ring's points are only the sculpt's, and the drag commits one history entry.
- **S1.** Each second pointer in the hold rows moves after its press, and the held sculpt then drives toward the picture's edge before the view and the ring are read, so the view and bounds assertions go red on their own when the guard is removed.

## Lead ruling after slice B review pass 9

- **D1.** A held sculpt owns the page's pointer input through one choke point rather than a guard per handler. A document-level capture-phase listener refuses every `pointerdown`, and the `click` it would produce, from any pointer other than the sculpt's own while a sculpt is held, stopping it before any toolbar button, `bindShape`, grip or viewport handler sees it. The per-handler guards already written stay as defence in depth. A hold row taps a tool button, one-to-one and Remove with a second pointer mid-sculpt and asserts that no tool, view or mark changes, no drag or move starts, the drag commits one history entry and no point leaves the image, red with the choke point removed.
- **S1.** A row reaches `sculptBegin` under a held drag, a button 2 pan drag under the sculptor followed by a touch press, and asserts no sculpt starts, red with the `drag` term trimmed from the guard. The `move` term gets a row the same way or is removed if no input can reach it.

## Lead ruling after slice B review pass 10

- **D1.** The gate remembers each pointer whose press it refused and refuses that pointer's `pointerup` and `click` until it lifts, whether or not the sculpt is still held by then. A row presses a second touch under the sculpt, ends the sculpt, then lifts the touch on a tool button and on rotate, and asserts neither acts.
- **D2.** While a sculpt is held the page's controls outside the sculpting viewport take no pointer input at all: a class on the document root sets `pointer-events: none` on the toolbar, the panels and every form control, so a default action such as a range drag cannot start, and the class lifts only when the sculpt has ended and every refused pointer has lifted. The scrubber's and the frame rate's `input` handlers also refuse a change while a sculpt is held, as defence in depth. A row touch-drags the scrubber mid-sculpt and asserts the frame, the selection and the committed ring are unchanged.

## Lead ruling after slice B review pass 11

- **D1.** The page must never stay inert once the sculpt has ended. The `pointer-events: none` class is tied to the held sculpt alone and lifts when the sculpt ends, whatever refused pointers remain. A refused pointer's late `pointerup` and `click` are still refused by the gate's memory, and that memory forgets a pointer on any of: its `pointerup` or `pointercancel`, a new `pointerdown` from the same pointer with no sculpt held, a `pointermove` or `pointerover` from it with `buttons` 0, and `blur` or `visibilitychange` to hidden with no sculpt held. Rows: a refused mouse press that never lifts, then the sculpt ends, then a click on a tool button acts. A refused touch that never lifts, then the sculpt ends, then the class is off and a mouse click acts. Both red without the new rule.

## Lead ruling after slice B review pass 12

- **S1.** The forgetting list in the ruling after pass 11 is amended. The hold class no longer reads the refused set, so `sculptRefused` and its `blur` and `visibilitychange` listeners are removed. The refusing layer, `sculptRefusedUp`, keeps its own clears (its pointer's lift or cancel, a fresh press with no sculpt held, a move or over with `buttons` 0) and deliberately survives a blur, so a touch pressed under the sculpt still cannot click after the sculpt ends. The gate's comment says so. A row clicks with a mouse down and up and no move after a refused press that never lifted, so removing the fresh-press clear goes red.
