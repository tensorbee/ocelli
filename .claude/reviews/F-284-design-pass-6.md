# F-284 design review, pass 6

Reviewed file: `.claude/plans/F-284-design.md` (1200 lines, working tree)
sha256: `f144a6537d17973194faf52aa0684c4abe2814c541d61d41bfe17c59aec60856`
(`shasum -a 256 .claude/plans/F-284-design.md`)
Reviewer: independent adversarial design reviewer, read only
Date: 2026-11-24
Tree: `sprint/s49` at `fa713c9a`, the plan modified in the working tree
(`git diff HEAD --stat` shows 263 insertions and 84 deletions)
Judged against: pass 5 in `.claude/reviews/F-284-design-pass-5.md`,
cornerstone3D 5.8.2 under `tools/oracle/node_modules/@cornerstonejs/tools/dist/esm`,
and the delta between the diff pass 5 saw and today's diff.

## Delta since pass 5

Five hunks changed: the new first bullet under "What the specification does
not cover" (plan 114-121), the selection-count and all-skipped sentence in
Scope 2 (plan 305-310), the minSpacing order in Scope 2 (plan 319-321), the
sculptor state-table row (plan 679) and the Deviations paragraph (plan
1002-1008). Nothing else moved apart from hunk offsets.

## Claims checked against 5.8.2

| Plan sentence | Evidence | Verdict |
|---------------|----------|---------|
| 5.8.2 normalises only when a contour is stored, through `updateContourPolyline` | `updateContourPolyline.js:9`, `:16` and `:33-35` measure the canvas polyline's winding and reverse to the target, called from the draw and edit loops at storage time | True |
| and never in `SculptorTool.js` | the file imports `getSignedArea` and `containsPoint` only (`:14`), its one `getSignedArea` call is the multi-selection skip at `:138`, it never imports `updateContourPolyline` or `getWindingDirection`, and `endCallback` (`:63-77`) only invalidates and triggers `HandlesUpdated` | True |
| after Flip H the reference pushes a stored contour outward over the cursor's far side | `sculpt.py` (copied from pass 5) walks case 1 with x negated without normalisation: area -1000, external, `aeAlt` -3.605240, count 17, through (1.1939, -9.9285) and (-1.1939, -9.9285). That ring is a cyclic rotation of fixture case 2, so the fixture row's raw-walk value is the same evidence | True for the external press, which is the AC2 Flip H case |
| the departure is measurably better, the push goes where the cursor is on every view | Flip H of case 1 normalised gives count 9 and the same ten-sample indent as case 1, against count 17 raw. AC2 (plan 756) asserts the flipped case is not pushed outward and names "a counter-clockwise or flipped ring pushed outward" as a wrong implementation | Supported |
| the selection count is taken once before the loop, a negative-area selection skipped when that count is above one | `SculptorTool.js:137` tests `contourSelections.length > 1` on a list the `for...of` never shortens | True |
| every selection skipped leaves the ring unchanged | the loop exits without reaching `:147-148`, so `points` is not spliced | True. "No entry" is this plan's choice and is stated as such |

Observation, not a finding: for an internal press after Flip H the raw
reference walk takes the increasing arc to 6.746833, count 17, over the
far side inside the region, so it shrinks the region rather than pushing it
outward. The new bullet's "outward" describes the external case only, but
"the push goes where the cursor is on every view" covers both, so nothing
in the plan is false.

## Pass 5 disposition

| Pass 5 | Disposition | Evidence |
|--------|-------------|----------|
| P5-D1 winding called the reference's rule | Closed in Deviations and the spec-gap list, one residue left, P6-N1 | Plan 114-121 names the per-push normalisation as a departure, cites `updateContourPolyline`, states the Flip H divergence and that the parity observation of the push direction excludes the flipped view. Plan 1002-1008 now names only the branches and the pairing as the reference's rule. The Parity paragraph (plan 975) was not edited, but it claims only "its direction rule against `:223-227`", which is identical in both, and the exclusion is stated at 120-121, so it is not false |
| P5-N1 selection condition and all-skipped entry | Closed | Plan 305-310 and state row 679 |
| P5-N2 minSpacing order | Closed | Plan 319-321 and state row 679 state the drop runs on the clockwise working copy before the reversal back. The optional fixture was not added. The order is now a single reading of the text, so an implementer has no choice to make, and a fixture would only guard against ignoring the stated order, which is review's job. Enough |

## New findings

### P6-N1. Nitpick. Two sentences still list the per-push normalisation under "the reference's rule"

Plan line 679 (state table, sculptor row) and plan lines 789-791
(Implementation step 2).

Evidence: row 679 reads "Points pushed by the reference's rule as Scope 2
states it: the client ring normalised clockwise by signed area before the
walk and the result reversed back, ...". Step 2 reads "applies the
reference's rule as Scope 2 states it: the client ring normalised clockwise
by signed area before the walk and the result reversed back, ...", and the
same sentence marks the minSpacing drop as "this plan's own floor" at
797-798 but gives the normalisation no such marker. Plan 114-121 now
records it as a departure from 5.8.2, so these two sentences contradict
that bullet. The plan's behaviour is right, only the attribution is wrong.
(Plan 1183-1185, "the sculptor follows its rule where the review found the
plan short of it", introduces the Orientation ruling whose own text says
"as the reference stores every closed contour", which is true, so it is not
included.)

Fix: in row 679 and step 2, follow "the client ring normalised clockwise by
signed area before the walk and the result reversed back" with "(this
plan's departure, What the specification does not cover)", as step 2
already does for the minSpacing floor.

## Counts and verdict

Defects 0, smells 0, nits 1.

Pass 5: 3 of 3 closed, P5-D1 leaving the residue P6-N1.

Verdict: ready. P6-N1 is a two-phrase attribution fix with no behaviour or
arithmetic attached, and it can be folded in without another pass.
