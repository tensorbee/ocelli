# F-284 slice A2a, review pass 4

Fix commit `2a953ba9`, applied by the coordinator, answering pass 3 S1, S2 and
N1 to N3 against `markNearGeometry` and its fixtures in
`packages/core/src/sculpt.ts` and `packages/core/src/sculpt.test.ts`. Reviewed
in the detached checkout `ocelli-wt/f284-rev`. The expected values were
recomputed in Python from the closed form. The code's own distances came from a
probe that bisects the radius at which `markNearGeometry` turns true, bundled
from the checkout's `sculpt.ts` with esbuild. Scripts are in the session
scratchpad under `rev-284e4/`.

## Pass 3 findings

- **S1 unpinned threshold, closed.** The new row "takes the on-axis form for a
  click a stated residue off the major axis" (`sculpt.test.ts:615-646`) uses
  the axis-aligned 25 by 10 ellipse at `(15, 1e-13)` and `(15, 1e-11)` and the
  1000 by 400 ellipse at `(500, 1e-8)`. Recomputed:

  | Ellipse | x | Evolute limit | `b sqrt(1 - x^2 / (a^2 - b^2))` |
  |---|---|---|---|
  | 25 by 10 | 15 | 21 | 7.559289460184544, which is 20 / sqrt 7 |
  | 1000 by 400 | 500 | 840 | 335.2326839390103 |

  Residues against the thresholds, `Number.EPSILON = 2^-52`:

  | b | Residue | `b^2 x 65536 x eps` | `b^2 x eps` | `b^2 x 256 x eps` | 1e-9 |
  |---|---|---|---|---|---|
  | 10 | 1e-13 | 1.455e-9, below | 2.22e-14, above | 5.68e-12, below | below |
  | 10 | 1e-11 | 1.455e-9, below | above | above | below |
  | 400 | 1e-8 | 2.328e-6, below | 3.55e-11, above | 9.09e-9, above | above |

  So every residue takes the snap under the real threshold, and each mutant has
  at least one residue it sends into the bisection. The comment's thresholds,
  1.455e-9 at `b = 10` and 2.33e-6 at `b = 400`, are right. The fixed code
  returns 7.559289460184545 at both small residues and 335.2326839390103 at
  1e-8, which is the closed form to the last digit or one ulp.

  Mutants at the threshold (now `sculpt.ts:263`, the comment grew two lines),
  each red, 1 failed of 22 in `sculpt.test.ts`, the new row, restored with
  `git checkout`:

  | Mutant | `(15, 1e-13)` | `(15, 1e-11)` | `(500, 1e-8)` |
  |---|---|---|---|
  | `b * b * Number.EPSILON` | 7.594792, red | 7.559787, red | 335.232386, red |
  | `b * b * 256 * Number.EPSILON` | 7.559289 | 7.559787, red | 335.232386, red |
  | `1e-9` | 7.559289 | 7.559289 | 335.232386, red |

  The absolute mutant is caught only by the 1000 by 400 row, 2.1e-4 below its
  lower radius, which is the shape the ruling excluded and now pinned.
- **S2 loose straddles, closed in the sense that matters.** The `(8, 6)` row is
  now 7.5594 and 7.5592 (`:611-612`) and the rotated row 4.5982 and 4.5980
  (`:703-704`). `sqrt(1036) / 7 = 4.59813626840888` and `20 / sqrt 7 =
  7.559289460184544`, and the code returns 4.598136268408881 and
  7.559289460184545, so each pair brackets its value on the 1e-4 grid and the
  pass 2 values 4.9156 and Infinity cannot pass. See N1 for the literal width.
- **N1, closed.** `sculpt.ts:251-253` drops the 2^-14 relative bound for the
  `b`-independent "about 2^-15 px for any b". Against the two measured numbers,
  1.242e-5 and 1.655e-5 are under 2^-15 = 3.05e-5, and the derivation in pass 3
  (one ulp of `b^2` in `t` moves `x1` by about `eps b^2 / q1`, 2^-16 at the
  threshold, two ulps 2^-15) supports it. The 1.242e-5 case is now described as
  a click that rounded just past the threshold into the bisection, which is
  what the fix round's log says at line 2614.
- **N2, closed.** The comment now says ten shapes with semi-axes up to 2000 by
  500, among them 1000 by 5 and 1000 by 999, seven frame rotations, q0 swept 0
  to 2a. The implementer's `thr.ts` has exactly ten shapes, `[25, 10], [100,
  20], [20, 8], [409.4, 122.82], [1000, 5], [59.9, 59], [200, 5], [3.7, 1.1],
  [1000, 999], [2000, 500]`, seven rotations, and `q0 = 2 a i / 800`. "Up to
  2000 by 500" alone would not describe 1000 by 999, but the sentence names it.
- **N3, closed.** The height bullet (`sculpt.ts:333-336`) now says the bracket
  is built in image space and mapped to client px by the page before it is
  passed. True of `page.html:10456-10461`, which builds the three-segment path
  from `note.points` with `mid = (a.x + b.x) / 2`, and it agrees with
  `docs/lld/public-api.md:379`.
- **Measured numbers.** 1.242e-5 and 1.655e-5 are printed by a script, the
  fix round's log at `i-284a4c/log.txt:2554-2555` (and again at 2589-2590):
  `worst below/at threshold: 1.242e-5 below a=3.7 b=1.1 rot=2.50 q0=0.185
  q1=-1.761e-11` and `worst just above threshold: 1.655e-5 above a=2000 b=500
  rot=2.50 q0=35.000 q1=1.455e-5`. The second is at 4 times the threshold, the
  top of the "just above" band, so "further past it" is accurate.

## Smell

None.

## Nitpick

- N1. `sculpt.test.ts:700-702` still says "The radii straddle the worked value
  to 1e-4", and read as "each radius within 1e-4 of the value" three of the six
  new radii are not: 4.5980 sits 1.36e-4 below 4.598136, 7.5594 sits 1.11e-4
  above 7.559289, and 335.2328 sits 1.16e-4 above 335.232684. The others are
  6.4e-5, 8.9e-5 and 8.4e-5 away. These are the radii pass 3 proposed, the
  bracket is 2e-4 wide on a 1e-4 grid, and the excess is at most 3.6e-5, so
  this is wording rather than pass 3 S2's class, where the gap was 80 times the
  claim. One-tick brackets meet the literal reading and the fixed code: 4.5982
  and 4.5981, 7.5593 and 7.5592, 335.2327 and 335.2326. Either those, or "on
  the 1e-4 grid".
- N2. `sculpt.test.ts:637` gives the 1000 by 400 distance as "about
  335.232682". The closed form is 335.2326839390103, so to six places it is
  335.232684. The radii are unaffected.

## Verified clean

- The production change is comment-only. The threshold expression is
  unchanged at `sculpt.ts:263`, and nothing else in `sculpt.ts` moved besides
  the two comments.
- Every new expected value recomputed independently, above. The new row's
  comment derivation, `10 sqrt(300 / 525) = 20 / sqrt 7` and `400 sqrt(1 -
  250000 / 840000)`, is correct.
- The new row and both tightened rows pass on the fixed code with margins
  6.4e-5 to 1.36e-4, all far above the code's 1e-15 agreement with the closed
  form, so none is fragile.
- Checks. `npx vitest run packages/core` 61 files, 1239 tests passed.
  `npx tsc --build` clean. `npx eslint packages/core/src` clean.
  `python3 scripts/prose_check.py` clean over 2021 files.
- The checkout is clean after the mutants, apart from this report and the
  pre-existing untracked `node_modules` symlink.

F-284 slice A2a, pass 4: 0 defects, 0 smells, 2 nitpicks.

Verdict: clean. Pass 3 S1, S2 and N1 to N3 are closed. Each of the three
threshold mutants now goes red, the expected values agree with the closed form,
and the rewritten comment sentences are true and backed by printed numbers. The
two nitpicks are test-comment wording and do not change what any assertion
proves.
