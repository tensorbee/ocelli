# F-263 review, final tree pass 1 (phase 1, completed)

**Reviewed**: `sprint/s48` HEAD `57008d7d`, tree `328e0879`, the story material landed in the integration commit `11ff810a`. Close-out delta read as `git diff a72a1261 11ff810a` (a72a1261 is the tree the S48 viewer sprint review read). Unstaged during the pass, not mine and not reviewed: `docs/sprints/CURRENT_SPRINT.md`.
**Author / reviewer**: story authored by GLM and the coordinator per the plan and progress records. Reviewer is an independent Claude microscope agent (reviewer B) that wrote none of this material.
**Result**: 2 defects, 0 smells, 2 nitpicks

## Acceptance challenged

- Review D3 (circle Area unit). Independently derived: Area is pi r squared, so its unit is the square of the Perimeter and Radius unit. dcmjs `Circle$1.contentItem` in `node_modules/dcmjs/build/dcmjs.es.js` defaults `areaUnit` to `"mm2"` and `unit` to `"mm"` (the installed copy is 0.52.2, the plan cites the 0.52.0 pinned dist). The writer now emits `mm2` at `mark-documents.mjs:344` and the reader does not read NUM units, so a saved circle still loads.
- Review D4 (B-spline refusal scope). Challenged with an adjacent discriminating case through the actual page function: a Catmull-Rom whose measure failed, followed by a valid spline. That case fails, see D1.
- Review S2 (library sentence and live Cardinal scale). The sentence is fixed. The live-scale half survives in one input state, see D2.
- P1-AC13 spline gestures, the six new controls and the save refusal sentence through the real served page (`marks-tools.mjs`).

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `npx vitest run page-spline.test.ts mark-documents.test.ts page-remote.test.ts` | tree 328e0879 | now | 0, 223 passed |
| Mutation: Area unit back to `geometryUnit` (`mark-documents.mjs:344`) | same | now | red, `an_added_reference_unit_codes_the_statistics_nums` fails, reverted |
| Mutation: B-spline branch refuses unconditionally (pre-fix code) | `page.html` splineGesture | now | red, both "accepts ... beside an earlier B-spline" cases fail, reverted |
| Mutation: `SPLINE_LIBRARY` back to `ETDRS_LIBRARY` | `page.html:9533` | now | red, the library sentence case fails, reverted |
| `node tests/browser/marks-tools.mjs` | release viewer rebuilt from this tree | now | 0, spline gestures, ETDRS anisotropic refusal, drag probe keeps nothing, angle save refusal |
| `node tests/browser/marks.mjs` | same | now | 0 |
| Scratch harness `rev-B/spline-repro.mjs` running the actual `splineGesture` text from `page.html` in a vm | same | now | reproduces D1, see below |
| Scratch harness `rev-B/scale-repro.mjs` running the actual `splineTypeToken` | same | now | reproduces D2, see below |

`git status --short` showed only the unrelated `docs/sprints/CURRENT_SPRINT.md` edit after every revert.

## Defects

### D1, a spline with no evaluated ring refuses Shift click adds on every later spline of the image

**Where**: `examples/folder-viewer/src/page.html:9570` to `:9573`, inside `splineGesture`.
**What**: in the add branch the loop refuses with "The spline's evaluated ring has not arrived, so the control point cannot be added yet." at the first non-linear spline whose `note.result` is null, before checking whether the click targets that spline at all. This is the same mechanism review D4 closed for the B-spline, left open on the neighbouring branch.
**Trigger**: on one image, place a Catmull-Rom spline whose measure is refused, for example four control points in bowtie order, which `spline_json_with_scratch` refuses as `SelfIntersecting` (`measure.rs`, the freeform rule) and `remeasure` leaves with `result = null` (`page.html:10141`, `:10161`). The note stays in the list (`addNote`, `:10107`). Then place a valid spline elsewhere and Shift click on its ring. The same happens transiently for any spline whose reply is still pending.
**Expected vs actual**: expected, the click adds a control point to the valid spline, exactly as it does when the list order is reversed. Actual, the status line shows the ring-not-arrived refusal and the valid spline is unchanged. Reproduced: `{"status":"The spline's evaluated ring has not arrived, so the control point cannot be added yet.","bPoints":4}`, and with the order swapped `{"orderSwapped":"","bPoints":5}`. Because the off-mark dispatch at `page.html:9041` also routes Shift clicks to `splineGesture`, a Shift click on empty image space shows the same refusal.
**Why it is wrong**: P1-AC13 (Shift click adds within the reference's `controlPointAdditionDistance` 6, `SplineROITool.js` 88 to 107) and the review D4 ruling that a refusal belongs to the spline the click targets.
**Smallest fix**: when `evaluated` is null for a non-linear spline, `continue` unless the click targets this spline's control polygon, for example refuse only when `core.nearestControlPointIndex(note.points, point, distance) >= 0` or some edge of the closed `note.points` polygon has `squaredDistanceToSegment(point, a, b) <= distance * distance`. Regression: a case in `page-spline.test.ts` with `[failedCatmull, validCatmullWithRing]` asserting the add lands on the second note and the status stays empty, beside the existing D4 cases.
**Scope**: present on HEAD. Affects the local spline tool only.

### D2, a Cardinal spline placed with an empty or invalid Scale follows the live Scale input on every later edit

**Where**: `examples/folder-viewer/src/page.html:9361` to `:9366`, `splineTypeToken`.
**What**: at placement the token is stored on the note as `cardinal:<scale>` when the input is a positive finite number, but as the bare `cardinal` when it is not. On every later `remeasure` (`:10193`) `splineTypeToken(note)` sees `type === "cardinal"` and reads `splineScaleInput.value` again, so the stored note does not fix its own scale.
**Trigger**: clear the Scale field, or type 0, then place a Cardinal spline. The route measures it at `Cardinal(0.5)` (`measure.rs` `spline_kind`, the bare token). Type 2 in Scale, then drag one control point of that spline.
**Expected vs actual**: expected, the edit re-measures at the 0.5 the mark was drawn and measured with. Actual, the request carries `cardinal:2`, so the ring, the area and the statistics of an existing mark silently change tension. Reproduced: `{"stored":"cardinal","requestAtPlacement":"cardinal","requestOnLaterEdit":"cardinal:2"}`. A valid placement is stable: `{"validPlacementStored":"cardinal:0.5","laterEdit":"cardinal:0.5"}`.
**Why it is wrong**: a measured value that changes without the user editing the parameter it depends on is the quietly wrong number class CLAUDE.md names. This is the surviving half of `S48-sprint-review-viewer.md` S2 ("Live spline scale"), which the close-out did not touch.
**Smallest fix**: return the stored token whenever a note carries one, for example first line `if (note && note.splineType) return note.splineType;`, so the live input is read only at placement. Regression: a vitest case over the actual `splineTypeToken` asserting that a note stored as `cardinal` still yields `cardinal` after the input changes.
**Scope**: present on HEAD, local spline tool only. Carried finding, now narrowed to the invalid-input state.

## Smells

None.

## Nitpicks

- N1. `examples/folder-viewer/src/more.html:155` says the "probe ... kinds save" and then "the grid and probe are not saved". The second probe is the drag probe, so write "the ETDRS grid and the drag probe are not saved", as `README.md:715` to `:716` already does.
- N2. `README.md:693` states "Ctrl click, Cmd click on a Mac, deletes one" as delivered behaviour, while the plan's Phase 1 close keeps the Windows and Linux chord a pinned row until a run on a non-macOS host observes it. A clause such as "observed on macOS only" would keep the README in step with the plan.

## Verified clean

- Review D3: the circle NUM order and units, Perimeter `mm`, Area `mm2`, Radius `mm`, statistics in the modality unit, against dcmjs's own `Circle$1` defaults. The `UNIT_CODES` entry `mm2` maps to code and meaning `mm2`. The reader ignores NUM units, so load is unaffected. The test pins the unit and goes red under mutation.
- Review D4: the B-spline refusal now judges its own target (evaluated ring for an add when present, control points otherwise), the three page-spline cases discriminate, the mutation to the old code is red.
- Review S2 first half: `SPLINE_LIBRARY` is a distinct constant used only by `splineGesture`, `ETDRS_LIBRARY` keeps its single use at `:9444`, and the harness loads the actual declaration.
- `marks-tools.mjs` and `marks.mjs` pass on a release viewer built from this tree. The README measurement paragraph (`README.md:656` to `:722`), the More row and the Use book save paragraph (`use.html:999`) were read against the code and the plan's phase 1 close. Nothing claims P1-AC5, P1-AC8, D9, P1-AC14 or the LivewireScissors comparison.

## Limitations and handoff

- No browser case drives a refused spline next to a valid one, so D1 is shown through the actual page function in a vm harness, not on the served page.
- No GPU path is involved. The four rows the operator carried to F-283 (P1-AC5, P1-AC8, D9, the Windows and Linux chord) and the open P1-AC14, P1-AC4 comparison and SIGMOID browser half were not re-examined beyond checking that no document claims them.
- No verify-ledger receipt exists for trees `eb8b7f6c` or `328e0879`. The sprint gate run is outside this pass.
- Next owner: an implementer fixes D1 and D2 in `page.html` with the two regressions named, then a fresh independent pass reviews that change.
