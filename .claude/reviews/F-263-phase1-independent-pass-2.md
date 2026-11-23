# F-263 phase 1, independent review, pass 2

Reviewer: Claude (Fable 5.1), read only. Tree `94fba55d` over the pass 1
tree `5e1fa94b`, GLM slices 8, 9 and 10 plus the coordinator's one-line
`client(page, 69, 48)` repair. The three `.claude/reviews/F-241-*` files are
ignored as instructed. The plan is byte-identical to pass 1 (`git diff
--stat` on it prints nothing), which matters below. Every changed gold was
recomputed in my scratch directory from the plan's transcription, with the
same Python Dijkstra as pass 1, never from the code.

## Golds recomputed

All of GLM's changed numbers match mine. Flat diagonal step
0.9333333333333333, cost(2,2) 1.8666666666666667, delta 1 score
1.4933333333333334, initial minimum 2.24, delta 2 scores 0.7466666666666667
and 1.5933333333333333 (exact 239/150, the f64 product is one ulp above, as
GLM disclosed). Step edge: ride 2.5533333333333332 with the per-step
breakdown 0.485, 0.5033333333333333, 0.0733333333333333,
0.5033333333333333, 0.5033333333333333, 0.485, straight route 4.2 with
0.915, three of 0.9333333333333333 and 0.485, the (4,0) to (5,0) step
0.485. `gmax` sqrt(2) = 1.4142135623730951 on the step edge, 0 on the flat
frame. D8: from the snapped (4,0), the click (5,5) snaps to (4,4) at
0.8 * 2.4066666666666663 = 1.9253333333333331 against 0.8 * 3.34 = 2.672,
its route (4,0) (3,1) (2,2) (3,3) (4,4), and the concatenated ring repeats
(3,1) and (2,2), so GLM's reading is right: the plan measures the completed
path like a freeform and `checked_region` (measure.rs 974 to 991) refuses
a ring that touches itself with code `self-intersecting`. The replacement
click (5,2) snaps to (4,1) at 0.6312447327281725 against 1.3632447327281725,
its route is the one step, and a searched closing from (4,1) to (0,5) would
cost 2.05 through (3,1) (2,2) (1,3) (0,4). The D5 browser click (35, 28.75)
is the Catmull-Rom top segment's midpoint, `30 - (5t - 5t^2)` at t = 1/2.

## The repairs, one by one

| Item | Verdict |
|------|---------|
| D1 | Correct and complete. `frame_gmax` (measure.rs 1617 to 1668) holds the next row, pairs `dx = g(x+1,r) - g(x,r)` with `dy = g(x,r) - g(x,r+1)` and ranges x < W-1, y < H-1, the reference's loops. `gmax` rides the reply's `window` object and both fixtures pin it. Red-capable, the coordinator's dropped-`dy` mutation fails the step-edge test and the pin itself would fail on any pairing error. |
| D2 | Correct and complete. Every comment gold now matches my recomputation, including the new per-step breakdowns. The LLD sentence at geometry.md 223 to 224 now says `dp` and `dq` scale before the `acos`. Comments only, nothing to run red. |
| D3 | Correct and complete. The four page sentences (page.html 1161 to 1164) and the four pin strings (preview.rs 345 to 348) agree character for character, checked side by side. Red-capable through the pin. |
| D4 | Correct, loop order x outer y inner (livewire.rs 506 to 511), doc rewritten. Not red-capable, no fixture holds an exact score tie. See N1. |
| D5 | Correct for the evaluated types (`Math.floor(onRing / 21)`, ring vertex `21k` is control point k, insertion at k + 1) and for Linear (`nearestEdgeIndex`, the closer of the two edges at the nearest vertex, wrap handled by the modulo). Two gaps, see S3. |
| D6 | Correct against TID 1410 and the ruling. The writer returns null when the gate withholds either axis (mjs 334), so no second Image Region is written. `buildDocuments` counts the null bidirectional in `unsaved` by kind (686 to 692), the status remark names the gate (page.html 10378 to 10382), the reader keeps answering two bare polylines, and the test pins null, `unsaved` equal to `{ bidirectional: 1 }`, `withoutNumber` 2 and `saved.marks` 2. Red-capable. But the plan's P1-AC9 and phase 1 item 7 still say the opposite, see S1. |
| D7 | Correct and complete. My scan of the three prose files finds semicolons only inside fenced code and the CSP header line, and the coordinator's prose check is green. |
| D8 | Correct and complete. `livewire_path_mode_ends_at_the_snapped_last_anchor` pins the seven-cell path, three anchors, `anchors[2] == points.last` and a measured area, so a route that appended a searched closing segment fails on length and on the last point. `livewire_retraced_edge_ring_is_refused` pins the original anchors' refusal by code and sentence. The browser half reads the drawn last point against the reply's last anchor. Red-capable. |
| D9 | Open, named with the two missing providers (a second-study `/synthetic` arm and an Image Laterality header), both outside the set. Not a repair, nothing faked. |
| S1 | Correct, `livewire_costs` errors map through `geom` (Frame to Attribute, Degenerate to Degenerate, measure.rs 2049). No fixture drives either arm, see N2. |
| S2 | Correct, the false tie claim is gone and the heap doc states the heap-position tie as part of the D14 divergence. |
| S3 | Correct and complete. Checked against the page: `let body = pointsAttr(points);` is line 8 of `postMeasure`, `    body` line 26, the first `\n}` after `function postMeasure` is the function's own close at line 28, and the measure call slice holds `\n    body\n`. Red-capable. |
| S4 | Correct branch (a group-level CIRCLE or ELLIPSE Image Region, one, which TID 1410 row 5 permits, counted in `withoutNumber` through the circle arm of `geometryWithheld`). Not red-capable, no test, see D1 below. |
| S5 | Partial. Statistics NUMs with an uncoded unit are refused (mjs 270 to 276) and named only when no NUM survives at all. With patient millimetres and an uncoded unit the three geometry NUMs are written and the four statistics vanish uncounted and unnamed. No test. See D1 below. |
| S6 | Correct, public-api.md 328 is past tense with the F-263 pointer. |
| S7 | Recorded open in GLM's notes. The acceptance record is the coordinator's, see the open rows below. |
| S8 | Correct, the citations are the plan's 0.52.0 lines. |
| S9 | Correct, the comment names the MeasurementUnitsCodeSequence version, the gap stays named and P1-AC8 open. |
| S10 | Resolved, and better than asked. The pass 1 tree did hold two Enter branches (10521 and 10526), both inside the Escape block, so Enter could never fire. The final tree holds one, after the Escape block and before the `draft` guard (page.html 10582 to 10588), which is the first tree where Enter closes a draft at all. GLM's "not present in the received tree" described a later index, not `5e1fa94b`. |
| S11 | Correct, `reason = "the plan's D3 buffers are one argument each"`. |
| S12 | The brief and the self-review carry the amendment record, the plan does not. The authoritative write set in `.claude/plans/F-263-design.md` still omits `serve.rs`, see S2 below. |
| N1 | Correct, `sentence()` returns the wrapped error's Display, `SpecRefusal::Named` carries a `String`. |
| N2, N3 | Correct. |
| N4 | Correct, the scratch directory and its imports are gone. The coordinator's `client(page, 69, 48)` matches `async function client(page, x, y)` at marks-tools.mjs 261 and the suite's other three call sites. |
| N5 | Correct, two use.html paragraphs with no claim the tree lacks. One nit, see N3. |

## Findings on the repairs

### D1. The S4 and S5 writer branches have no test, and S5 is partial

`mark-documents.mjs` 262 to 276 and 356 to 371 write document content
(a group-level CIRCLE or ELLIPSE, and the refusal of uncoded statistics)
that no case in `mark-documents.test.ts` drives. A regression that dropped
the numberless circle again, or wrote `(1, UCUM, "no units")` again, goes
green. And the S5 branch quietly drops the four statistics NUMs when the
geometry NUMs survive, because `geometryWithheld`'s circle arm answers
false once Perimeter, Area and Radius exist, so neither `withoutNumber` nor
any remark names the loss. Correct content: two cases, a circle with
`result` lacking `stats` asserting one group-level SCOORD, zero NUMs,
`withoutNumber` 1 and the reader answering `circle`, and a circle with
patient spacing and `stats.unit` of `"SUV"` asserting three NUMs, zero
statistics NUMs and a count the status line names (a new counter or the
existing `withoutNumber` with its sentence widened).

### S1. The plan still contradicts the D6 ruling

Plan phase 1 item 7 and P1-AC9 say the bidirectional saves "with the
geometry NUMs withheld (the two axes)". The tree now withholds the group
and counts it as not saved. The plan is unchanged, so the acceptance
record would cite a row the tree fails on its own words. The amendment the
coordinator ruled must be written into the plan (item 7, P1-AC9, and the
P1-AC8 rejected column that motivated it) before the record closes.

### S2. The write-set amendment is not in the plan

The authoritative phase 1 write set still names neither `serve.rs` nor the
rule's own "amend and independently review this set". A brief and a
gitignored scratch file are not the plan. Add `serve.rs`, the `/measure`
dispatch only, with `index.ts` and `preview.rs` by their existing
sentences, and cite pass 1 S12 and this pass as the review.

### S3. D5 is asserted by count alone, and the pre-reply fallback is wrong

The browser gesture row asserts `afterAdd === 5`, which an insertion into
the wrong segment also satisfies, so the D5 repair is not red-capable.
Assert the inserted point's position, `note.points[1]` within the gesture
distance of (35, 28.75). And `splineGesture` falls back to `note.points`
as the ring while a reply is pending (page.html 8834), where
`Math.floor(onRing / 21)` is 0 for every vertex, so a Shift click before the
first reply lands inserts after control point 0 whatever the segment.
Refuse the add while `note.pending` is true, or use the Linear edge rule
on the control polygon in that state.

### N1. D4 has no tie fixture

The order change is the plan's and the reference's, but no fixture holds
two square candidates with an equal score, so a reverted loop order goes
green. A crafted non-flat window where two candidates tie would pin it.

### N2. S1's mapping is untested

No fixture drives `livewire_costs` into `Frame` or `Degenerate` through the
route, so a return to the `WindowCap` mislabel goes green.

### N3. Plan jargon in product copy

`use.html` 859 says the six controls "carry no key until OQ3 is answered".
OQ3 is a label inside the plan, not a thing a reader of the book can find.
"have no key yet" is the README's own phrasing and suffices.

### N4. The probe readout regex admits integers only

`PROBE_READOUT` is `-?\d+ HU`. The `/value` text is `format!("{value}")` on
an f32, so a frame whose slope is not 1 reads `40.5 HU` and fails the
regex. True on the synthetic, brittle on any other fixture the suite may
later open. `-?\d+(\.\d+)? HU` costs nothing.

## The Ctrl click, a ruling

`pointerMode` (page.html 9044) answers "pan" for button 0 with Ctrl before
the tool is consulted, and `bindShape`'s handler returns on `event.ctrlKey`
(9796), so on Windows and Linux the plan's N10 Ctrl click can never reach
`splineGesture`. The plan's word is "click", and the page already tells a
click from a drag by `travel < 5` at pointer up (8389, 8395, 8510, 8538).
The resolution the plan and the base page both support, without changing
either's word: record `ctrlKey` on the `drag` object at the press, and at
pointer up, when the mode is pan, that flag is set, `travel < 5` and the
tool is spline, run the delete on the nearest control point within the
gesture distance of the press point, doing nothing when none is within
reach. A Ctrl drag still pans, Cmd on macOS keeps the pointer-down path,
and the page sentence and the README, which both promise "Ctrl click, Cmd
click on a Mac", become true. Until slice 11 lands, both sentences
overstate on Windows and Linux.

## What is open, and what blocks

| Row | State | Blocks the phase 1 record? |
|-----|-------|----------------------------|
| P1-AC13 Ctrl click | Slice 11 in flight, one browser row red | Yes. An acceptance row whose Windows and Linux half is false, with the page and README claiming it, cannot be recorded as open while the copy says otherwise. Land slice 11 or change both sentences first. |
| P1-AC4 node comparison | Never run | Blocks the D14 claim, not the record. The heap doc (livewire.rs 575 to 583), the LLD (geometry.md 212 to 230) and the plan call the snap and queue divergence "measured". Nothing has measured it. Either run the pinned `LivewireScissors` in node on the step-edge fixture and record the point-set difference, or reword both to "named, not yet measured" before the record. |
| P1-AC5 laterality | No provider in the set, refusal kept | No, as a named open row, provided the plan carries the ruling and the row's evidence cell says the browser half and the laterality half are unobserved. |
| P1-AC8 Cobb version | No `sr.ts` extension by ruling | No, as a named open row, with the plan amended to say the version is not written and why. |
| P1-AC14 latency | Deferred by the standing rule | No, as a named open row with its workload and build still stated. |
| D9 ETDRS browser half | Two providers outside the set | No, as a named open row, with the two providers named as the next action. |
| S1 and S2 above | Plan text | Yes in the sense that the record cites the plan: the three amendments (D6 shape, the write set, the open rows) must be in the plan file, not in briefs, when the record is written. |

## Verdict

The nine pass 1 defects are repaired, D1 and D8 with red-capable fixtures
whose golds I reproduce exactly, D6 against the coordinator's ruling and
TID 1410. What remains on the repairs is one untested writer branch pair
with a partial refusal, two plan amendments that live only in briefs, one
count-only assertion, and the Ctrl click, which is the one open item that
must land before the phase 1 acceptance record is written.

1D/3S/4N
