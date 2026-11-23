# F-263 phase 1, independent review, pass 3

Reviewer: Claude (Fable 5.1), read only. Tree `b718b819` over the pass 2
tree `94fba55d`, GLM slices 11 and 12, plus the coordinator's staged plan
amendment "Lead amendment after the phase 1 implementation review,
2026-11-20". Every number below was recomputed in my scratch directory from
the plan's transcription, and the P1-AC4 claim was reproduced by my own
Float32 and 256-bucket replay of the pinned `LivewireScissors.js` in
Python, not by trusting GLM's node run.

## Slice 11, the chord

N10's wording is "Ctrl click on Windows and Linux and Cmd click on macOS,
because macOS Ctrl click opens the context menu", and P1-AC13 repeats it.
The platform split the slice built is that sentence and nothing else:
`MAC_PLATFORM` (page.html 1073), `bindShape` and `beginGrip` route Shift,
Cmd and, off macOS, Ctrl on a placed spline to `splineGesture`
(9838 to 9846, 9929 to 9937), and every other Ctrl press returns to the
page's pan as before. N10 supports it. My pass 2 travel rule was one
resolution the plan allowed, this is the other and it is the plan's own
words, so no objection.

Is the Windows and Linux half pinned? Yes, by the suite: `deleteChord` is
`Control` when `process.platform` is not darwin (marks-tools.mjs 427), and
the page's `MAC_PLATFORM` reads the same host's `navigator.platform`, so a
Linux or Windows run of `gate viewer-browser` drives the Ctrl path. It has
been observed only on macOS (the coordinator's receipt), so it stands as a
pinned row whose non-macOS observation is open, not as an unpinned row.

The page sentence "Ctrl click, Cmd click on a Mac, deletes one" and the
README's same words are true on every platform by code reading: on macOS
the sentence promises Cmd and Ctrl keeps the pan, elsewhere Ctrl deletes.
One trade GLM named and the copy does not: off macOS a Ctrl press inside a
spline's hit band but farther than six screen pixels from every control
point now belongs to the gesture and does nothing, where before it panned.
See N1.

The suite's delete click moved to the added point (35, 28.75), the only
click that restores the 84-vertex ring and the 47.79 mm2 gold. GLM's
reasoning is right. The comment's area for the corner-delete alternative,
76.81126305397419, is 76.81126305397443 by exact rational evaluation (the
difference is the floating sum order at the thirteenth digit), see N2.

## Slice 12, item by item

| Item | Verdict |
|------|---------|
| D1 (S4, S5) | Correct, complete, red-capable. `withheldStatistics` counts the finite statistics a reply carries whose unit has no entry in `UNIT_CODES`, `buildDocuments` returns `uncodedStats` in both shapes, the status names it. The two cases hold against the sources: the numberless circle writes one group-level SCOORD (111030, DCM, "Image Region") with its SELECTED FROM IMAGE child, which TID 1410 row 5 permits one of, zero NUMs, `withoutNumber` 1, and the reader answers `circle`. The SUV case keeps Perimeter, Area, Radius in dcmjs 0.52.0's circle order (17868 to 17896, confirmed in the pinned build), values 18.8495559215, 28.2743338823, 3 at twelve significant digits, zero statistics NUMs, `uncodedStats` 4, `withoutNumber` 0. One floor question on the unit map, see S1. |
| The `.d.mts` change | A necessary consequence, not scope creep. The plan names the declaration in the phase 1 write set three times (lines 994, 1532 and 1556, "`mark-documents.mjs` and `.d.mts`", "its declaration and tests"). Pass 1 called the untouched file correct only because no export had changed then. The ruling added a counter to `Built`, and a declaration that omits a returned field is a typecheck failure, so the two lines are the ruling's own. |
| S3 | Correct, complete, red-capable. The add is refused by name for the evaluated types while no ring has arrived (page.html 8838 to 8856), Linear proceeds on its control polygon, and the browser row now asserts the inserted point at index 1 within 1e-4 of (35, 28.75), the neighbours (30,30) and (40,30), and the ring at 105 vertices after the add (five segments of 21) and 84 after the delete. An insertion into any other segment fails on the neighbour check. |
| N1 (tie fixture) | Correct and red-capable, every number matches mine. Grey 1 when x + y >= 18, window 11 by 11 at (2,2), start frame (10,10), gmax sqrt(2). Frame (8,9) and (9,8) are each one flat axis step 0.8073892492435488 and one ridge step 0.03666666666666667, settled bitwise equal at 0.8440559159102154. Scores tie at 0.7252447327281725, the centre's initial minimum is 0.8 * 2.1364451651537646 = 1.7091561321230118, the runner-up (9,9) scores 0.7466666666666667. The x-outer order answers (8,9), the y-outer order answers (9,8), so the swap goes red. GLM's flat-frame impossibility argument holds. One wrong working number, see N3. |
| N2 (Frame arm) | Correct. LINEAR centre -1.79e308 and width 1.79e308 overflow the lower bound to -inf while the upper stays finite at -8.95e307, every grey normalises to inf/inf = NaN, `frame_gmax` keeps 0 because `NaN > gmax` is false, and `livewire_costs` refuses `Frame`, mapped to code `attribute`, never the cap. The Degenerate arm is pinned at the geom seam, and GLM is right that the route cannot place an anchor outside its own window. |
| P1-AC4 | Reproduced independently. My Float32 replay of the pinned reference with its 256-bucket rounded queue answers the step edge as the same seven cells [0,5] [0,4] [1,3] [2,2] [3,1] [4,0] [5,0] with an accumulated cost of 2.553333282470703, and the flat frame as the bare goal at Infinity, exactly GLM's observation. The heap doc and the LLD now say "named", the observation being point-set. The row is no longer open. |
| N3, N4 | Correct. `use.html` says "have no key yet", the two probe regexes admit the fraction. |

## The plan amendment

It answers pass 2 S1 (P1-AC9 and Scope item 7 "read with this ruling",
the withheld bidirectional writes no group and is counted by kind) and S2
(`serve.rs` for the `/measure` dispatch, `index.ts`, `preview.rs`, with the
two review passes as its independent review), fixes the chord as N10
written, records P1-AC5, P1-AC8, P1-AC14 and D9 open with their missing
providers, and states the evaluated-ring gold rule I confirmed in pass 1.
Its P1-AC4 sentence ("recorded as an open observation until it is run") is
now satisfied by slice 12 and can be read as closed. Nothing in the tree
contradicts it.

## Findings

### S1. The page's unit map is narrower than the reference's

`UNIT_CODES` (mark-documents.mjs 81 to 86) holds mm, mm2, HU and the degree.
dcmjs 0.52.0's `knownUnits` (16803 to 16927) also codes `{counts}`,
`{counts}/s`, `{propcounts}`, `{propcounts}/s`, `cm2`, `cm2/ml`, `%`,
`Bq/ml`, `mg/min/ml`, `umol/min/ml`, `ml/min/g` and the five SUV forms
`g/ml{SUVbw}`, `g/ml{SUVlbm}`, `g/ml{SUVlbm(James128)}`,
`g/ml{SUVlbm(Janma)}`, `cm2/ml{SUVbsa}`. A PET or NM circle whose modality
unit is one of those is coded by the reference and refused by this page, so
the S5 refusal, correct against a quietly wrong "no units", sits below the
floor the reference sets for every unit it knows. Correct content: extend
`UNIT_CODES` with dcmjs's `knownUnits` by code value, keep the refusal for
anything outside that set, and pin one of the added units in the S5 case.

### N1. The chord trade is not in the copy

A Ctrl press on a spline's band far from any control point does nothing
off macOS where it panned before. One clause in the spline sentence and the
README ("a Ctrl click on the spline itself away from a control point does
nothing") would make the copy exact.

### N2. One comment area is off at the thirteenth digit

marks-tools.mjs 424, 76.81126305397419 should read 76.81126305397443 (exact
rational over the four-point Catmull-Rom ring, 21 chords). Comment only.

### N3. One working number in the tie fixture's comment is wrong

crates/ocelli-geom/tests/livewire.rs, the tie test's comment says the
entering ridge cell's Laplace kernel value is 9. Over the 5 by 5 kernel at
frame (8,9) the bright taps are p42, p33, p32 (weight 2), p24 and p23
(weight 2), which sum to 7. The flag is 0 either way, so no assertion
moves.

## Readiness

Phase 1 is ready to compose onto the sprint composition. The nine pass 1
defects and the pass 2 defect are repaired with red-capable controls whose
golds I reproduce, the plan amendment carries the rulings and the open rows,
and the remaining findings here are one floor widening of a unit map and
three comment or copy nits that can land in the sprint review loop. The
named open rows are P1-AC5 (no laterality provider), P1-AC8 (no unit
version field), P1-AC14 (deferred latency), D9 (no isotropic second study)
and the Windows and Linux chord as a pinned row observed on macOS only.
P1-AC4 is closed by the reproduced observation.

0D/1S/3N
