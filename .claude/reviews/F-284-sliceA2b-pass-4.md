# F-284 slice A2b, review pass 4

Fix round d826e3bf on the lead ruling 9279a1ad, over fix round 2
ea44b7f6. Scope: `git show HEAD`, which is `packages/core/src/sculpt.ts`,
`packages/core/src/sculpt.test.ts` and `docs/lld/public-api.md`, judged
against pass 3 and the sections "Lead rulings for the sculptor push, slice
A2b review pass 2" and "Lead ruling for the sculptor push, slice A2b
review pass 3" in `.claude/plans/F-284-design.md`. A final read covered
the whole push, `git diff 63813291..HEAD -- packages/core docs`.

Method. The port was rebuilt with esbuild into `scratchpad/rev-284p4/`.
Pass 3's `refpush.mjs`, `refpushi.mjs`, `sweep.mjs`, `sweep3.mjs`,
`modulo.mjs` and `pin.mjs` were copied there unchanged, with pass 3's
build kept beside it as `sculpt-p3.mjs`. `sweep4.mjs` runs pass 3's six
generators with the same seed and, for every push, compares the port
with the literal reference, with the ruled reference (`refpushi.mjs`
with the 1e-5 modulo 2 pi angle rule on, then a result of fewer than
three points turned to null), and with pass 3's build. `three.mjs`
re-derives each fewer-than-three case from the literal reference and
measures its length before the drop. `len3.mjs` counts pushes whose
result has exactly three points.

## Pass 3 findings

| Finding | State | Evidence |
|---------|-------|----------|
| D1 the 1e-5 upper bound unpinned | closed | Two tests pin the fifth ring with (4, 10) moved to (4.00022, 10) and (3.99978, 10), gaps -1.0999758e-5 and +1.1000242e-5, asserting 34 and 8 points. `pin.mjs` on the rebuilt port: the port and the literal reference both give 34 and 8 there, and dx +-1.8e-4 (gap -+9.0e-6) is null in the port. Tolerance 1e-4, 1e-3 and 0.3 each go red, 2 of 42, both new tests. |
| S1 the contract does not state the tolerance | closed | `public-api.md:381` reads "an entry and exit angle whose gap, measured modulo 2 pi, is at most 1e-5 rad is a no-op that commits nothing, a departure, the reference comparing the angles exactly", and `sculpt.ts:932-939` states the same gap, modulo and departure in the null list. |
| N1 a push returning fewer than three points | closed by the pass 3 ruling | `sculpt.ts:1000` returns null on `spaced.length < 3` after the drop. Two tests, the point-guard path (2 points) and the minSpacing path (1 point). `< 2` goes red, 1 of 42, the point-guard test. The LLD and the doc comment name the case. The lower side is pinned, the upper is not, see D1 below. |
| N2 stale count-0 wording, unreachable branch, misnamed test | closed, one phrase left | The branch is gone, the fifth case's comment now says the gap guard decides the no-op and that "unchanged" means the input not mutated, and the title reads "returns null when the entry and exit angles are equal, leaving the ring unchanged". The new comments name a reference branch that does not exist, see N1 below. |

## Differential

`sweep4.mjs`, pass 3's six generators and seed:

| Generator | Pushes | Differ from literal | Differ from ruled | Reference under 3 points | Port non-null there | Differ from pass 3's build | Of those, not a fewer-than-three case |
|-----------|--------|---------------------|-------------------|--------------------------|---------------------|----------------------------|----------------------------------------|
| starFloat | 256120 | 0 | 0 | 0 | 0 | 0 | 0 |
| selfIntInt | 190527 | 0 | 0 | 0 | 0 | 0 | 0 |
| selfIntFloat | 190548 | 220 | 0 | 220 | 0 | 220 | 0 |
| dense | 781607 | 0 | 0 | 0 | 0 | 0 | 0 |
| figure8 | 349108 | 0 | 0 | 0 | 0 | 0 | 0 |
| nearFifth | 180000 | 119799 | 0 | 0 | 0 | 0 | 0 |

The port agrees with the ruled reference on all 1947910 pushes. The new
rule turns 220 pushes to null, all in `selfIntFloat`. In every one the
literal reference returns a 2-point ring and the ruled angle reference
the same 2 points, so each really has fewer than three. `three.mjs`
reruns the reference with a negative `minSpacing` on those 220 and gets
3 points each time: the page's own spacing of 1 px takes a 3-point push
to 2. That corrects pass 3's N1, which said the page's `minSpacing` of 1
made the drop path unreachable. It is reachable, and the ruling now
covers it. The 119799 `nearFifth` differences are the pass 2 angle
ruling's no-op, unchanged from pass 3. `sweep.mjs`, pass 2's script
unchanged, gives the same 220 null mismatches in `selfIntFloat` and 0
elsewhere, 1767910 pushes.

## The removed branch

`count === 0` was unreachable once the gap guard was in place. `a0` and
`a1` are reduced into [0, 2 pi), and the guard returns unless `gap = (a1
- a0 + TAU) % TAU` lies strictly between 1e-5 and 2 pi - 1e-5. Internal:
`ae` is `a1` when `a1 >= a0` and `a1 + 2 pi` otherwise, so `|a0 - ae|`
is `gap` in both branches. External: `aeAlt` is `a1 - 2 pi` when `a1 >
a0` and `a1` otherwise, so `|a0 - ae|` is `2 pi - gap` in both. Either
span is above 1e-5 rad, far beyond the 1e-15 rounding in the separate
subtraction, so `Math.ceil(span / 0.25)` is at least 1. Measured: the
only differences between this build and pass 3's across 1947910 pushes
are the 220 fewer-than-three cases, each a sub-3-point ring in pass 3's
build and null here. `modulo.mjs` gives 32 of 32 ok, as it did in pass 3.

## Null cases against the code

`sculptPush` returns null on non-finite `x`, `y`, `radius` or
`minSpacing` or a non-positive radius (`:960-967`), fewer than three input
points (`:969`), a missing or non-finite point (`:973`), no crossing
(`:981`, no vertex within the radius or every vertex within it), a null
from `sculptApplySelections` (`:986`: the angle guard at `:822`, every
selection skipped, and the malformed-selection returns no closed ring
walk produces), and a result of fewer than three points (`:1000`). The
LLD paragraph and the doc comment (`:929-939` and the refusal sentence
at `:948-950`) name each of these, the angle rule with its 1e-5 bound
and modulo, and the fewer-than-three result as a stated departure.

## Defects

**D1. `packages/core/src/sculpt.ts:1000`, the fewer-than-three guard is
pinned only from below.** Changing `spaced.length < 3` to `<= 3` leaves
the suite green, 42 of 42, as does pass 3's D1 shape the other way
round. A pushed ring of exactly three points is a valid closed contour,
and the sweeps produce 979 of them (`len3.mjs`: 495 in `selfIntInt`, 484
in `selfIntFloat`) that such a slip would silently turn into no-ops.
Removing the guard altogether goes red, 2 of 42, so only the boundary
itself is unheld. CLAUDE.md's section 27.3 check, that a test fails when
the code is wrong, fails at the one number the ruling introduced.

Failure scenario. A tidy-up to "at most three" or `<= 3` passes the
suite and a drag that reduces a small contour to a triangle does nothing
and commits nothing, with no test able to see it.

Fix: add a push whose result has exactly three points and assert the
3-point ring, measured against the literal reference. The sweeps show
such rings exist at the page's `minSpacing` of 1. The implementer
constructs and measures the case.

## Smells

None.

## Nitpicks

**N1. `sculpt.ts:784-785` and `:831-833`, the new comments name a
reference branch that does not exist.** The doc says "which is why the
reference's count 0 branch has no counterpart here", and the inline
comment says "the branch the reference reaches through its exact
isEqual is unreachable here". `interpolatePoints` in the pinned
`SculptorTool.js` (212-234) has no count 0 branch: at count 0 its loop
runs once and pushes one point at the angle 0 / 0, NaN. It reaches count
0 because it has no angle guard, not through `isEqual`, which guards the
point length with a 1e-5 tolerance, as the same doc comment says a few
lines further down. Harmless, but "exact isEqual" contradicts the
paragraph around it. Fix: "the reference has no count 0 branch, and at
count 0 its loop divides 0 by 0".

## Mutations

Each applied to `sculpt.ts`, `sculpt.test.ts` run, the file restored with
`git checkout`.

| # | Mutation | Result |
|---|----------|--------|
| M1 | angle tolerance 1e-5 to 1e-4, both sides | red, 2 (both bound pins) |
| M2 | angle tolerance to 1e-3 | red, 2 |
| M3 | angle tolerance to 0.3 | red, 2 |
| M4 | `spaced.length < 3` to `< 2` | red, 1 (the point-guard 2-point test) |
| M5 | `spaced.length < 3` to `<= 3` | **green, 42 of 42** (D1) |
| M6 | the fewer-than-three guard removed | red, 2 |

## Verified clean

- The new tests' numbers: gaps -1.0999758e-5 and +1.1000242e-5, the
  34-point ring (internal long way, count 26) and the 8-point ring
  (count 1), and the literal reference agreeing at both, by `pin.mjs`.
- The two fewer-than-three tests reach the guard by the paths their
  comments name, the point guard pushing no samples and a `minSpacing`
  of 1000 keeping only the first point, and both assert the input is
  not mutated.
- The whole push's exports are unchanged since pass 3: `sculptPush`
  alone is added to `index.ts` and the census.
- `npx vitest run packages/core`: 61 files, 1259 tests passed.
  `npx tsc --build`: clean. `npx eslint packages/core/src`: clean.
  `python3 scripts/prose_check.py`: OK over 2025 files.
- `git status` is as found apart from this report, the pre-existing
  untracked `node_modules` link only.

F-284 slice A2b, pass 4: 1 defects, 0 smells, 1 nitpicks.

Verdict: not clean. D1 needs a push whose result has exactly three points
pinned, so the guard's boundary is held from above. N1 is a wording fix
in two comments.
