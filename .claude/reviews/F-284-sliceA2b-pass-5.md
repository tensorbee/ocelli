# F-284 slice A2b, review pass 5

Fix round 26e42ff9 over fix round 3 d826e3bf. Scope: `git show HEAD`,
which is `packages/core/src/sculpt.ts` and `packages/core/src/sculpt.test.ts`,
judged against pass 4 and the lead rulings in
`.claude/plans/F-284-design.md`.

Method. The port was rebuilt with esbuild from HEAD into
`scratchpad/rev-284p5/`. Pass 4's scripts were copied there, and
`refpush.mjs` was replaced by pass 1's literal transcription
(`rev-284p1/refpush.mjs`), so every "literal" figure below is that file.
`d1.mjs` runs the new test's input through the literal transcription, the
ruled reference and the port. `sweep5.mjs` is `sweep4.mjs` with only the
random source changed, see the method note.

## Pass 4 findings

| Finding | State | Evidence |
|---------|-------|----------|
| D1 the fewer-than-three guard pinned only from below | closed | The new test "commits a push whose result is exactly three points" uses the 13-point integer ring, cursor (-2.0352718234062195, -4.847538471221924), radius 12.641392469406128, minSpacing 1. `d1.mjs`: the literal transcription returns exactly `[[19,28],[5.270117505338077,5.469248350314466],[7.10353707426647,3.886703081275721]]`, bit for bit the test's expected ring, and the ruled reference and the port return the same. With a negative minSpacing the literal result is still 3 points, so the case sits on the boundary itself and not on the drop. The port agrees with the literal reference on all 13 rotations of the ring. `origin.mjs` regenerates the selfIntInt generator and finds this ring and circle at trial 5, so "copied from the review's selfIntInt sweep" is true. |
| N1 two comments naming reference branches that do not exist | closed | `sculpt.ts:784-786` and `:833-835` now say the reference has no count 0 branch and that at count 0 its loop divides 0 by 0. Checked against the pinned `@cornerstonejs/tools` 5.8.2 `SculptorTool.js` 212-234: `interpolatePoints` has no count 0 branch and no angle guard, and at count 0 the loop runs once with `a = 0 / 0`, NaN. Its only `isEqual` (217) tests `vec3.length(p1 - p0)` against 0, and `@cornerstonejs/utils` `isEqual` defaults to `DEFAULT_EPSILON = 1e-5` with `<=`, so "only guards a point length with a 1e-5 tolerance" is exact. |

## The older sentence at sculpt.ts 787-788

"The lead ruling for review pass 2 departs from the reference, which
compares the angles exactly and has no angle guard". True as a statement
of behaviour. The reference never tests the angles for equality, but its
only angle comparisons, the ternaries `a1 < a0` and `a1 > a0` choosing
`ae` and `aeAlt` (224-225), are exact, so only bit-equal angles give a
zero span and reach the 0 / 0 step, and angles 1e-9 apart walk an arc.
That is what the ruling's 1e-5 gap departs from. The same phrase at
`:818` and `:939` and in `public-api.md:381` is true on the same reading.
Not filed: it could read as an equality test beside "has no angle
guard", but nothing in it is false.

## Mutations

Each applied to `sculpt.ts:1002`, `sculpt.test.ts` run, the file restored
with `git checkout`.

| # | Mutation | Result |
|---|----------|--------|
| M1 | `spaced.length < 3` to `<= 3` | red, 1 of 43, the new exactly-three test |
| M2 | the guard removed | red, 2 of 43, the point-guard 2-point test and the minSpacing 1-point test |
| M3 | `spaced.length < 3` to `< 2` | red, 1 of 43, the point-guard 2-point test |

The boundary is now held from both sides.

## Differential

`sweep4.mjs`, pass 4's script and seed, against the rebuilt port:

| Generator | Pushes | Differ from literal | Differ from ruled | Reference under 3 points | Port non-null there |
|-----------|--------|---------------------|-------------------|--------------------------|---------------------|
| starFloat | 256120 | 0 | 0 | 0 | 0 |
| selfIntInt | 190527 | 0 | 0 | 0 | 0 |
| selfIntFloat | 190548 | 220 | 0 | 220 | 0 |
| dense | 781607 | 0 | 0 | 0 | 0 |
| figure8 | 349108 | 0 | 0 | 0 | 0 |
| nearFifth | 180000 | 119799 | 0 | 0 | 0 |

0 differing pushes against the ruled reference out of 1947910, the same
figures as pass 4. `sweep.mjs` gives the same 220 null mismatches in
selfIntFloat and 0 elsewhere. The 220 and 119799 literal differences are
the two rulings, the fewer-than-three null and the 1e-5 gap no-op.

Method note, about the evidence and not the slice. The sweeps' generator
`seed = (seed * 1103515245 + 12345) % 2147483648` runs in doubles, where
the product passes 2^53 and loses its low bits, so it falls into a cycle
of 10466 draws after 5354 (`cycle.mjs`). The selfIntInt generator
repeats every 454 trials, so the 1947910 pushes of passes 3 to 5 hold far
fewer distinct cases than their count suggests. `sweep5.mjs` replaces
only the random source with mulberry32 and was run at two seeds:

| Seed | Pushes | Differ from ruled | Reference under 3 points | Port non-null there |
|------|--------|-------------------|--------------------------|---------------------|
| 12345 | 1957626 | 0 | 343 (32 starFloat, 159 selfIntInt, 152 selfIntFloat) | 0 |
| 777 | 1960007 | 0 | 265 (22, 186, 57) | 0 |

So the agreement stands on genuinely varied input too, and the
fewer-than-three case is reached from integer rings and star rings as
well, which the short-cycle sweep never showed. Later passes should use
`sweep5.mjs`'s random source.

## Defects

None.

## Smells

None.

## Nitpicks

**N1. `sculpt.test.ts:1426-1428`, the new test cites a scratch file as
its source.** "The expected ring is printed from the reference
transcription, rev-284p4/refpush.mjs" names an untracked file in a
session scratchpad that a restart wipes, so nobody reading the test can
resolve the citation. It is also not the literal copy: `rev-284p4/refpush.mjs`
tests the point length against 1e-5 where `rev-284p1/refpush.mjs` tests
exact equality, which agree here because the ring's points are at least 1
apart. Every other test in the file cites `SculptorTool.js` line ranges.
Fix: drop the scratch path and cite `SculptorTool.js` 97-309 in the
pinned 5.8.2 tools package with closed = true, as the sentence already
does after it.

## Verified clean

- The new test's input and expected ring, reproduced independently by
  the literal transcription, bit for bit.
- Both corrected comments against `SculptorTool.js` 212-234 and
  `@cornerstonejs/utils` `isEqual`.
- `npx vitest run packages/core`: 61 files, 1260 tests passed.
  `npx tsc --build`: exit 0. `npx eslint packages/core/src`: exit 0.
  `python3 scripts/prose_check.py`: OK over 2026 files.
- `git status` is as found apart from this report, the pre-existing
  untracked `node_modules` link only.

F-284 slice A2b, pass 5: 0 defects, 0 smells, 1 nitpicks.

Verdict: clean on defects and smells. D1 and N1 of pass 4 are closed and
the port agrees with the ruled reference on every push swept. N1 here is
a one-line citation fix in a test comment.
