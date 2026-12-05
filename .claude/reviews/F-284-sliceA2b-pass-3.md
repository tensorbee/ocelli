# F-284 slice A2b, review pass 3

Fix round ea44b7f6 on the lead ruling correction 58ec717c, over the slice
3b0237ac and fix round 1 0cadda81. Scope: `git diff 0cadda81..HEAD`, which
is `packages/core/src/sculpt.ts`, `packages/core/src/sculpt.test.ts` and
`docs/lld/public-api.md`, judged against pass 2 and the section "Lead
rulings for the sculptor push, slice A2b review pass 2" in
`.claude/plans/F-284-design.md`. A final read covered the whole push,
`git diff 63813291..HEAD -- packages/core docs`.

Method. The port was rebuilt with esbuild into `scratchpad/rev-284p3/`.
Pass 2's `refpush.mjs`, `sweep.mjs`, `nearangle.mjs` and `wrap.mjs` were
copied there unchanged. `refpushi.mjs` is `refpush.mjs` with one
instrumentation line after `ae` is chosen: it counts every pair whose gap
`(a1 - a0 + 2 pi) % 2 pi` is non-zero and at most 1e-5 from 0 or 2 pi, and
behind a flag returns null there, which makes it the literal reference
with the ruling applied. `sweep3.mjs` runs pass 2's five generators plus a
sixth, `nearFifth`, the Tests row's fifth ring with vertex (4, 10) moved
by up to 3e-4 px and rotated by a random angle about the circle centre,
and for every push compares the port with the literal reference and with
the ruled reference and classifies each difference. `modulo.mjs` drives
`sculptApplySelections` with hand-set entry and exit angles. `pin.mjs`
measures the fifth case at gaps either side of 1e-5.

## Pass 2 findings

| Finding | State | Evidence |
|---------|-------|----------|
| D1 exact angle equality | closed in code | `sculpt.ts:815-818` returns false on `gap <= 1e-5 \|\| gap >= TAU - 1e-5` with `gap = (a1 - a0 + TAU) % TAU`, before `ae` is chosen. `nearangle.mjs` now returns null at dx 0, +1e-6, -1e-6 and +1e-4 (gaps 0, -5.0e-8, +5.0e-8, -5.0e-6), where pass 2 measured 34, 8 and 34 points. Three new tests pin both signs and the wrap. The tolerance's upper bound is unpinned, see D1 below. |
| S1 null cases | closed | `public-api.md:381` and `sculpt.ts:925-929` now read "a push whose ring never crosses the cursor circle, with no vertex within the radius or with every vertex within it". The drop reads "to the last kept point ... the ring's first point compared with nothing" in the LLD and "the last kept point" at `sculpt.ts:888`. See "Null cases against the code" below. The tolerance the equal-angle case now carries is not in either, see S1 below. |
| N1 point guard unpinned | closed | "keeps the 1e-5 point guard on a 5e-6 px entry and exit vertex pair". Reverting the guard to exact equality turns it red, 1 of 38, and the mutated build returns 16 points, the 4 kept plus the 12 samples the test comment names. |
| N2 drop comment sentences | closed | `sculpt.ts:893-900` attaches the never-read value to `sculptData.maxSpacing`, says the helper takes its own spacing argument, and narrows the claim to "the only adjacent-pair spacing walk". |

## Differential

`sweep.mjs` unchanged: 0 differing pushes of 1767910, null mismatches
included, the same total pass 2 ran.

`sweep3.mjs`:

| Generator | Pushes | Differ from literal | Near-equal gap | Differ, gap not near | Near, no difference | Differ from ruled |
|-----------|--------|---------------------|----------------|----------------------|---------------------|-------------------|
| starFloat | 256120 | 0 | 0 | 0 | 0 | 0 |
| selfIntInt | 190527 | 0 | 0 | 0 | 0 | 0 |
| selfIntFloat | 190548 | 0 | 0 | 0 | 0 | 0 |
| dense | 781607 | 0 | 0 | 0 | 0 | 0 |
| figure8 | 349108 | 0 | 0 | 0 | 0 | 0 |
| nearFifth | 180000 | 119799 | 119799 | 0 | 0 | 0 |

Every one of the 119799 differences is a push where the literal reference
reached a pair whose gap modulo 2 pi is non-zero and at most 1e-5 rad, and
every such push differs. All are null in the port and a ring in the
reference, which is the ruling's no-op. No difference has any other cause,
and the port agrees with the ruled reference on all 1947910 pushes. The
five random generators never produce a near-equal gap, so the departure is
invisible outside the constructed case, as the ruling expects.

## Modulo and bound

`modulo.mjs`, internal and external each:

| Raw entry, exit | Gap modulo 2 pi | Result |
|-----------------|-----------------|--------|
| 0.3, 0.3 | 0 | null |
| 0.3, 0.3 + 5e-6 | 5e-6 | null |
| 0.3, 0.3 - 5e-6 | 2 pi - 5e-6 | null |
| 0.3, 0.3 + 9.9999e-6 | 9.9999e-6 | null |
| 0.3, 0.3 + 1.0001e-5 | 1.0001e-5 | ring, 5 and 30 points |
| 0.3, 0.3 - 1.0001e-5 | 2 pi - 1.0001e-5 | ring, 30 and 5 |
| 0.3, 0.3 + 1.1e-5 and + 1e-4 | above 1e-5 | ring |
| 3e-6, -2e-6 | 2 pi - 5e-6, straddling 0 | null |
| -2e-6, 3e-6 | 5e-6, straddling 0 | null |
| 6e-6, -6e-6 | 2 pi - 1.2e-5 | ring |
| pi - 3e-6, -pi + 2e-6 | 5e-6, straddling pi | null |
| -pi + 6e-6, pi - 6e-6 | 2 pi - 1.2e-5 | ring |
| 0, 2 pi - 5e-6 | 2 pi - 5e-6 | null |

A gap of 2 pi - 5e-6 counts as equal and no gap above 1e-5 either way
round is treated as equal. `pin.mjs` on the fifth ring agrees: dx +-1.8e-4
(gap -+9.0e-6) is null, dx +-2.2e-4 (gap -+1.1e-5) gives 34 and 8 points,
as the literal reference does. With the guard in place the `count === 0`
branch at `sculpt.ts:825` is unreachable: internally `|ae - a0|` is the
gap and externally it is 2 pi minus the gap, both above 1e-5.

## Defects

**D1. `packages/core/src/sculpt.ts:816`, the ruling's 1e-5 upper bound is
unpinned.** The ruling says gaps "at most 1e-5 rad are equal", so a gap
above it must push. The three new tests all sit at 5e-8 rad, and the
sculptor tests stay green, 38 of 38, with the tolerance changed to 1e-4,
1e-3, 1e-2, 0.1 and 0.3 rad. Only narrowing it below 5e-8 (4e-8) goes
red. CLAUDE.md's section 27.3 check, that a test fails when the code is
wrong, fails for the one number this round introduced.

Failure scenario. A tolerance of 0.1 rad, a plausible slip for a "small
angle", passes the suite and turns every push whose entry and exit
midpoints are within 0.1 rad of each other into a silent no-op: a drag
that grazes the contour with a narrow dent does nothing and commits
nothing, with no test able to see it.

Fix: pin both sides of the bound on the fifth ring, dx -2.2e-4 at (4, 10)
(gap +1.1e-5) asserting the 8-point ring the literal reference returns,
and dx +2.2e-4 (gap -1.1e-5) or the wrap variant asserting the 34-point
ring, with a dx +-1.8e-4 (gap -+9.0e-6) null case if the implementer wants
the inside of the bound held near it too. The implementer measures the
expected rings.

## Smells

**S1. `docs/lld/public-api.md:381` and `sculpt.ts:921-929`, the contract
does not state the tolerance.** Both say "an equal entry and exit angle is
a no-op" and "the equal-angle no-op". Since 58ec717c "equal" means a gap
of at most 1e-5 rad measured modulo 2 pi, a stated departure, and only the
internal `pushArcSamples` comment (`:780-786`) says so. Failure scenario:
a page test written from the LLD, as the hard rules require, reads the
no-op as exact equality and expects the 8-point ring for a 5e-8 rad gap,
which is null. Fix: in both places, "an entry and exit angle whose gap,
measured modulo 2 pi, is at most 1e-5 rad is a no-op that commits
nothing, a departure, the reference comparing them exactly".

## Nitpicks

**N1. `sculpt.ts:921-929` and `public-api.md:381`, a pushed ring can come
back with fewer than three points.** The input refuses a ring of fewer
than three, but `sculptPush([(-20, 5), (9.999998, 0), (10.000003, 0)], 0,
0, 10, 1)` returns the two points (10.000003, 0), (-20, 5), the point
guard pushing no samples, and a large `minSpacing` returns one point. The
reference does the same in the point-guard case, and the page's
`minSpacing` of 1 makes the second unreachable there, so this is recorded
rather than required. Pre-existing, not raised before. The contract could
say whether the page commits such a ring.

**N2. `sculpt.ts:778-779`, `:825-827` and the fifth-case test comment, the
"count 0" mechanism is stale.** The doc says `pushArcSamples` "Returns
false when the entry and exit angles are equal, count 0", and the fifth
case's comment says "count is 0, and the push returns the ring unchanged".
The no-op is now decided by the gap guard at `:816`, and `count === 0` is
unreachable after it (see "Modulo and bound"). The test's title, "returns
the ring unchanged when the entry and exit angles are equal", also reads
against its `toBeNull()` assertion, the ring unchanged meaning the input
not mutated. Harmless, but the next reader looks for the no-op in the
wrong place.

## Null cases against the code

`sculptPush` returns null at `sculpt.ts:956` (non-finite `x`, `y`,
`radius` or `minSpacing`, a non-positive radius), `:959` (fewer than
three points), `:963` (a non-finite or missing point), `:971` (no crossing,
every vertex out or every vertex in, a vertex on the circle counting as
out per the strict `<` at `:635`), and `:976` through
`sculptApplySelections`, which returns null on the equal-angle gap
(`:873-874`), on every selection skipped (`:884`), and on an empty pairing
or a selection missing its `relIndex` or its entry (`:859-861`,
`:870-871`). The last three cannot arise from a closed ring's walk, whose
crossings alternate and pair, so the LLD's list is exact apart from S1's
tolerance. `sculptPush([(-1, -1), (1, -1), (0, 1)], 0, 0, 10, 1)` is null,
the all-inside case the LLD now names. The drop keeps a point when its
distance to the last kept point is at least `minSpacing` (`:913`), so
"closer than" drops, the first point is always kept, and the LLD and the
doc comment describe it truthfully.

## Mutations

Each applied to `sculpt.ts`, `sculpt.test.ts` run, the file restored with
`git checkout`.

| # | Mutation | Result |
|---|----------|--------|
| M1 | modulo removed, `Math.abs(a1 - a0) <= 1e-5` | red, 1 (the wrap test) |
| M2 | modulo removed, `gap = a1 - a0` kept with both tests | red, 6 |
| M3 | the `gap >= TAU - 1e-5` side removed | red, 2 (negative gap, wrap) |
| M4 | tolerance 1e-5 to 1e-4 | **green, 38 of 38** (D1) |
| M5 | tolerance to 1e-3, 1e-2, 0.1, 0.3 | **green, 38 of 38 each** (D1) |
| M6 | tolerance to 1e-7 | green, 38 of 38 |
| M7 | tolerance to 4e-8 | red, 3 |
| M8 | point guard back to exact equality | red, 1 (the point guard pin) |

## Verified clean

- The three angle tests' comments: the exit midpoint (4.0000005, 2), the
  gaps -5e-8 and +5e-8, the 34 and 8 points under exact equality, and the
  wrap test's rotation, which measures entry 0 and exit -5.0e-8 rad, so it
  does straddle 0 and 2 pi and M1 shows it.
- The ruling's own numbers in `F-284-design.md`: a 1e-6 px move gives a
  5e-8 rad gap and a 34-point lap under exact equality, measured.
- The whole push's exports: `sculptPush` alone is added to `index.ts` and
  the census, `sculptApplySelections`, `dropBelowSpacing` and
  `SculptIntersection` stay internal.
- `npx vitest run packages/core`: 61 files, 1255 tests passed.
  `npx tsc --build`: clean. `npx eslint packages/core/src`: clean.
  `python3 scripts/prose_check.py`: OK over 2024 files.
- `git status` is as found apart from this report, the pre-existing
  untracked `node_modules` link only.

F-284 slice A2b, pass 3: 1 defects, 1 smells, 2 nitpicks.

Verdict: not clean. D1 needs the 1e-5 bound pinned from above, a gap just
over it on the fifth ring asserting the pushed ring. S1 needs the
tolerance and the modulo stated in the LLD and the `sculptPush` doc
comment.
