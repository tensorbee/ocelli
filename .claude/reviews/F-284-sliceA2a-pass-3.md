# F-284 slice A2a, review pass 3

Fix round `e83da1f1` over `5ac64e90`, the eraser's per-kind near test
`markNearGeometry` in `packages/core/src/sculpt.ts`. Reviewed in the detached
checkout `ocelli-wt/f284-rev` against pass 2, the page's drawing in
`examples/folder-viewer/src/page.html`, and an independent closest-point solver.
Scripts are in the session scratchpad under `rev-284e3/`.

## Pass 2 findings

- **D1 on-axis cancellation, closed.** `ellipseDistance` now takes the on-axis
  closed form when `q1 <= b * b * 65536 * Number.EPSILON`
  (`sculpt.ts:261`). The pass 2 page simulation `page.ts`, re-run against the
  fix, reports 0 of 9918 clicks more than 1e-3 px wrong. `int.ts` returns the
  limit for every integer click on the `(0, 0)`-`(40, 30)` major axis, `(8, 6)`
  7.559289 against 20 / sqrt 7, `(4, 3)` 4.879500, none Infinity. A fresh
  sweep, twelve ellipses (axis aligned, 3-4-5, 0.3, 30 degrees, 1.1, 2.5 and
  -0.9 rad, 0.6 by 0.2 up to 2000 by 500, near circle 50 by 49.99), both pair
  orders, three centres, 151200 clicks, against a solver that samples the
  world-frame outline `c + a cos th u + b sin th w` with `u` and `w` taken from
  each pair's own direction at 4096 steps and refines every local minimum by
  200 ternary steps, no use of the code's frame:

  | Click class | Clicks | Worst error px | Near or far mismatch at 10 |
  |---|---|---|---|
  | on the major axis, built in world coordinates | 21600 | 1.1e-12 | 0 |
  | on the minor axis | 7200 | 3.4e-12 | 0 |
  | 1 to 2^40 ulps off the major axis | 43200 | 1.07e-5 | 0 |
  | threshold / 16 to threshold x 16 off the axis | 21600 | 1.22e-5 | 0 |
  | uniform over a square of side 6a | 57600 | 9.9e-12 | 0 |

  The threshold scales with `b^2`, which is relative to `b` and not absolute,
  and `b^2` is the scaling that keeps the bisection's absolute error constant:
  near the pole `t + b^2 = b^2 q1 / x1`, so one ulp of `b^2` in `t` moves `x1`
  by about `Number.EPSILON b^2 / q1` px, at most about 2^-15 px at the
  threshold whatever `b` is. The snap's own error is at most `q1`, 5.8e-5 px at
  `b = 2000`. The comment's numbers, 1.242e-5 px at the threshold and 1.655e-5
  px past it, are what the implementer's `thr.ts` printed in the fix round's
  log, and my sweep's 1.22e-5 agrees. See N1 for one clause of that comment.
  The `(8, 6)` row is at `sculpt.test.ts:605-612` and the rotated row is
  tightened at `:670-671`, but neither straddles to 1e-4, see S2.
- **S1 untested edges, closed.** Each of the four pass 2 survivors is now red,
  1 of 21 failing each, restored with `git checkout`: height
  `points.slice(0, 3)`, text `x < maxX`, text `y < maxY`, anchor `< radius`.
  Recomputed by hand: `(78, 10)` and `(40, 18)` on the right and bottom edges,
  78.6 and 43.9 from the anchor, `(79, 10)` and `(40, 19)` outside both,
  `(0, -10)` 10 from the anchor above the top edge at -4, `(90, 100)` 0 off the
  last leg and 40 from the mid column, `(90, 105)` 5 off it and 40.3 from the
  mid column.
- **N1, closed.** `sculpt.test.ts:278` says 3.1. **N2, closed.** The doc
  comment and `docs/lld/public-api.md:379` both name the chain of fewer than two
  points. **N3, closed in the LLD.** The LLD now says the page builds the
  bracket in image space and maps its four points through `imageToClient`,
  which is `page.html:10456-10461` (the bracket from `note.points` with
  `mid = (a.x + b.x) / 2`). The doc comment's height bullet does not carry that
  clause, N3 below.

## Smell

### S1. No fixture pins the snap threshold, and a threshold 65536 times smaller passes every test

`packages/core/src/sculpt.ts:261`, the fixtures at
`packages/core/src/sculpt.test.ts:605-612` and `:670-671`.

Both D1 fixtures put the click about 8.9e-16 off the axis, one ulp of the frame
rotation, which is 25 times below even `b * b * Number.EPSILON`. So the tests
prove a snap exists, not where it sits. Mutants with all 21 tests green:

- `q1 <= b * b * Number.EPSILON`. Over the sweep it returns Infinity on the
  major axis, 34 near or far mismatches at radius 10, and the page simulation
  has 287 of 9918 clicks more than 1e-3 px wrong, among them rotation 270,
  centre `(150, 172)`, offset -10, 11.546 against 11.922.
- `q1 <= b * b * 256 * Number.EPSILON`. Worst 2.97e-3 px, 5 mismatches at 10.
- `q1 <= 1e-9`, the absolute threshold. Worst 1.9e-2 px near the axis.

The last is the shape the ruling excluded, and nothing would turn red if it
came back. Fix: a row whose click sits a stated residue off the axis between
`b^2 Number.EPSILON` and the threshold, straddled to 1e-4. Two that work: the
axis-aligned 25 by 10 ellipse at `(15, 1e-13)`, true 7.5593, where the first
mutant returns 7.5948, and at `(15, 1e-11)`, where the second returns 7.5598.
The 1000 by 400 ellipse at `(500, 1e-8)`, true 335.23268 per the on-axis
limit, where the absolute mutant returns 335.23239.

### S2. The D1 fixtures do not straddle their worked values to 1e-4, and the comment says they do

`packages/core/src/sculpt.test.ts:665-671` and `:611-612`.

The comment at `:667-668` says "The radii straddle the worked value to 1e-4",
but the radii 4.6 and 4.59 sit 1.9e-3 above and 8.1e-3 below 4.5981, so any
distance in (4.59, 4.6] passes. The `(8, 6)` row's 7.56 and 7.55 sit 7e-4 above
and 9.3e-3 below 7.5593. Each still kills the pass 2 values (4.9156, Infinity),
but this is the pass 2 fixture defect's class: an assertion weaker than the
comment beside it. Fix: radii 4.5982 and 4.5980, and 7.5594 and 7.5592, which
the fixed code meets (4.598136, 7.559289), or a comment that states the width
the radii actually have.

## Nitpick

- N1. `packages/core/src/sculpt.ts:251-252` says that above the threshold "that
  relative error is under 2^-14". The relative error in `x1` at the threshold is
  about `x1 / (65536 b^2)`, at most `1 / (65536 b)`, so it is under 2^-14 only
  for `b` above about half a px. The `b`-independent bound is the absolute one,
  about 2^-15 px, which is the number the ruling cares about. The fix round's own
  log also says the 1.242e-5 "at the threshold" case is a click that rounded one
  ulp past the threshold into the bisection, so it is not a snap error. Neither
  changes behaviour.
- N2. `packages/core/src/sculpt.ts:255-256` summarises the measured shapes as
  "semi-axes 3.7 by 1.1 to 2000 by 500". `thr.ts` ran ten shapes including 1000
  by 5 and 1000 by 999, which that range does not describe.
- N3. `packages/core/src/sculpt.ts:331-333`, the height bullet of the doc
  comment, lacks the image-space bracket clause the LLD gained for pass 2 N3,
  and slice A2b will read the export's comment as well as the LLD.

## Verified clean

- The snap branch subsumes the removed `q0 === 0 && q1 === 0` case: `q0 = 0` is
  below the limit, `cosT = 0`, and it returns `b`, or `a` when `a = b` and the
  limit is 0. `a = b` never reaches the `cosT` division. `cosT < 1` holds
  inside the limit, so the `sqrt` is real. The threshold uses the swapped `b`
  when the pairs arrive minor first.
- The rest of the eraser re-read whole, `segmentDistance`, `chainDistance`,
  `pairDistance`, `ellipseDistance`, `markNearGeometry` and its refusals,
  `eraseNearest` and the exports at `packages/core/src/index.ts:239-240`.
  Nothing new beyond the above.
- LLD. `docs/lld/public-api.md:379` matches the code on every input shape:
  probe any number of points, text three, length and arrow two, height four as
  an open chain, angle three, bidirectional and Cobb four as two pairs, rect four
  closed, contour, spline and livewire two or more closed, circle and ellipse
  four in either pair order, ETDRS one centre plus `chains` of two or more
  points each, and the refusal list.
- Mutations red, each restored with `git checkout`: the four pass 2 survivors
  (1 each), the threshold back to `q1 === 0` (2), the threshold raised by 2^32
  (2).
- Checks. `npx vitest run packages/core` 61 files, 1238 tests passed.
  `npx tsc --build` clean. `npx eslint packages/core/src` clean.
  `python3 scripts/prose_check.py` clean over 2020 files.

F-284 slice A2a, pass 3: 0 defects, 2 smells, 3 nitpicks.

Verdict: not clean. D1 and S1 of pass 2 and its three nitpicks are closed, and
the function is right to about 1.2e-5 px everywhere I measured. S1 and S2 are
test strength: the snap threshold is unpinned and the D1 fixtures are looser
than their comment says.
