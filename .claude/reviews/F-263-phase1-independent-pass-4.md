# F-263 phase 1, independent review, pass 4

Reviewer: Claude (Fable 5.1), read only. Tree `d4d72cce` over the pass 3
tree `b718b819`: GLM slice 13 (six files) and the coordinator's two
assertion changes in the tie fixture. Every value was recomputed in my
scratch directory, and the unit map was compared against my own mechanical
extraction of `knownUnits` from the pinned dcmjs 0.52.0 build at
`tools/oracle/node_modules/dcmjs/build/dcmjs.es.js` (16803 to 16927), not
from GLM's registry fetch.

## S1, the unit map

The pinned 0.52.0 `knownUnits` holds twenty-three entries, four more than my
pass 3 list (`ml/g`, `/cm`, `umol/ml`, `g/ml{SUVibw}` were missing from the
review, not from the reference), and GLM found them. `UNIT_CODES`
(mark-documents.mjs 101 to 126) carries every one of the twenty-three by
code value with the reference's meaning, each matched against my
extraction: mm, mm2, `[hnsf'U]`, `{counts}`, `{counts}/s`, `{propcounts}`,
`{propcounts}/s`, cm2, cm2/ml, %, Bq/ml, mg/min/ml, umol/min/ml, ml/min/g,
ml/g, /cm, umol/ml, the five SUV forms and `g/ml{SUVibw}`, plus the
reference's own `mm²` and `HU` aliases (16944 to 16954) and the Cobb degree.
The reference's `px` and `px²` aliases map to its `(1, UCUM, "px")` and are
not copied, which keeps the page's refusal for a unit the reference calls
no unit. The refusal beyond the set stands (`statsCoded` at 327). The new
case `an_added_reference_unit_codes_the_statistics_nums` pins `Bq/ml` with
meaning "Becquerels/milliliter" on the four statistics NUMs only, the three
geometry NUMs in mm, seven NUMs in dcmjs's circle order with the twelve
digit values, `uncodedStats` 0. Correct, complete and red-capable. The doc
comment's transcription matches the build entry for entry.

## N1, N2, N3

- N1. The clause "A chord press on the spline itself away from a control
  point does nothing." sits in the tool-spline sentence (page.html 1171)
  and the README (602 to 603). No pin names the spline sentence, so nothing
  moves. The copy is now exact on every platform.
- N2. 19917775/259308 is the exact shoelace of the four-point Catmull-Rom
  ring at 21 chords by my own rational evaluation, 76.81126305397443, and
  26.88 mm2 stands. Comment only.
- N3. The kernel sum at frame (8,9) is 7, the taps p23 (weight 2), p24,
  p32 (weight 2), p33 and p42, as my pass 3 recomputation gave. Comment
  only, the flag stays 0.

## The coordinator's two assertions

The tie now compares `winner.to_bits()` with `loser.to_bits()`, which is a
stronger statement than the value equality it replaces and keeps the
assertion a tie rather than a tolerance. The gold is compared within 1e-12
of 0.8440559159102154. In f64 the chain is `0.8073892492435488 + 0.11 *
(TWO_THIRD_PI * (atan2(1, 0) + atan2(0, 1)))`, whose ridge step is
0.03666666666666667 and whose sum is the literal itself, bit for bit, on
this libm. Across libms `atan2(1, 0)` is the correctly rounded PI/2
everywhere, so the only slack is one or two ulps in the product, about
1e-17. The bound is four orders above that slack and ten orders below the
distance to the runner-up (0.7466666666666667 against 0.7252447327281725
in score, 0.0893 in settled cost), so it cannot admit a wrong cell and
cannot fail on rounding. It is tighter than the file's own 1e-9 for the
flat length. Red-capability is unchanged: the snap assertion `(6.0, 7.0)`
is untouched, and with the loops swapped the same field answers `(7.0,
6.0)`, as my simulation of both orders in pass 3 showed. The fixture stays
red on the swap.

## Verdict

`d4d72cce` is the tree to compose. Every finding of the four passes is
repaired or ruled and recorded in the plan, the recomputed golds match, and
the open rows are the named ones: P1-AC5, P1-AC8, P1-AC14, D9 and the
Windows and Linux chord as a pinned row observed on macOS only.

0D/0S/0N
