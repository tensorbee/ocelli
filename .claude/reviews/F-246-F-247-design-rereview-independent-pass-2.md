# F-246 and F-247 design re-review, independent pass 2

Read-only review on 2026-11-20 by the pass-1 reviewer (Claude, Fable 5.1),
bounded to GLM's amendments on tree 4d9a9ea1 over composition 82d5cfa7. Only
the two plans differ (F-246 +151/-1, F-247 +114/-1). Nothing was built or run
beyond git plumbing, reads and exact rational plus binary32 arithmetic. GLM's
handoff and brief under `/private/tmp/S48-plans-GLM/` were read whole.

## F-246

### D1, the replacement fixture (correct)

Stored `[[0,3],[2,4]]`, rescale 1/0, LINEAR centre 2.75 width 4, output 0..255,
Grey, AC2 weights (.1875,.0625,.5625,.1875) at index (x .25, y .75), target 4x4
pixel (1,2). Recomputed from PS3.3 C.11.2.1.2 by exact fractions: c' = 2.25,
w' = 3, lower 0.75, upper 3.75, corners f(0) = 0 by the ymin branch,
f(3) = 191.25, f(2) = 106.25, f(4) = 255 by the ymax branch. Correct order
3825/32 = 119.53125. Corners rounded first 955/8 = 119.375. Stored blended
first 33/16 = 2.0625, windowed 1785/16 = 111.5625. Nearest reads stored 2,
106.25. All as the amendment states.

Both quantizers as the tree defines them, read on 82d5cfa7:

| Order | Value | display_index (floor of value + 0.5) | ramp coordinate, bin, byte |
|---|---|---|---|
| Correct | 119.53125 | 120 | 15/32 exactly, bin 480, 119.648 to 120 |
| Corners-first | 119.375 | 119 | 0.468137, bin 479, 119.399 to 119 |
| Stored-first | 111.5625 | 112 | 0.4375 exactly, bin 448, 111.681 to 112 |
| Nearest | 106.25 | 106 | 0.416667, bin 426, 106.203 to 106 |

Correct and corners-first land on distinct bytes under both consumers, 120
against 119, and stored-first and Nearest are distinct from both and from each
other. Corner bytes 191 (191.25, native floor(191.75), ramp bin 768) and 106
agree between quantizers, so the corners-first blend is one number and no
per-consumer split is needed. No exact half-even tie occurs at any ramp byte.
The old fixture's failure is restated correctly (bin 544 for both 135.46875
and 135.625, byte 136).

Binary32 was checked in the tree's own operation order: `apply_window`
(lut.rs:798) as `adjusted_center`, `adjusted_width`, `((x - c') / w' + 0.5) *
range + ymin`, then `blend_points`' accumulation. The one non-representable
intermediate, -0.25 / 3 for stored 2, rounds back to exactly 106.25 at the
multiply, and the correct blend is exactly 119.53125, coordinate times 1024
exactly 480.0. The value sits on the lower edge of bin 480, so an
implementation that accumulates in another order and loses one ulp reads bin
479 and byte 119, the wrong order's byte. Name that sensitivity when the test
is written (N1). Not a defect, the plan pins the operation order it emulated.

### Browser suites (holds, one nit)

The four named suites exist on 82d5cfa7 and `worker.mjs` does not. The
placement (AC9's lifecycle in remote-display.mjs, the `commands` fields in
render-worker.test.ts, the generation pairing in page-remote.test.ts) matches
what each file holds. N2: `src/decode-worker.test.ts` joins the write set
while carrying no F-246 control. A write set names files the story writes, so
drop it rather than keep it "so the write set names only files that exist".

### Evidence path (defect)

The amendment replaces the `/private/tmp` path with a citation of
`F-246-design-codex-pass-3.md` "whose reviewer review_f265 recomputed the
fixture's exact fractions and elementary binary32 operations against plan
SHA256 d7bc3c0c...". That review examined the pre-correction plan (centre 128
width 256) and recomputed the `[[0,1],[2,5]]` fixture, the very paragraph this
amendment supersedes as non-discriminating. It contains no arithmetic for the
2026-11-18 LINEAR_EXACT correction and names no arithmetic passes. The
correction's evidence is `F-246-F-247-mask-fixture-arithmetic-codex-pass-1.md`
and `-pass-2.md`, staged in the canonical sprint index (blobs present in tree
5d0480c2) and absent from GLM's worktree only because that worktree branched
from the composition. The brief pointed GLM at pass-3 "and the arithmetic
passes it names", so the misattribution originates in the brief, but the
staged text is what will be tracked and it attributes evidence to a review
that does not hold it. D1. The fix is a citation swap once the coordinator
carries the two arithmetic passes into the composition. The sentence "are not
present on this worktree, which the handoff records as an open question" is
worktree-relative prose in a tracked plan and should go with it (S1).

### Eleven packed discriminants (holds)

`packages/core/src/commands.ts:23` declares `PackedCommand`,
`crates/ocelli-viewport/src/boundary.rs:25` to `:45` declares `KIND_FIT` 1
through `KIND_SCROLL` 11 (as `u16`), and `commands.rs:718` is `fn decode(kind:
u16, ...)`. Verified by text.

### Prose (defects in operator-facing text)

Every collapsed space in the F-246 amendment, with the correct spelling:
"4335/32 =135.46875" and "1085/8 =135.625" (space after =), "bin544" (bin 544),
"byte136" (byte 136), "asserting135" (asserting 135), "rescale1/0" (rescale
1/0), "centre2.75 width4, output0..255" (centre 2.75 width 4, output 0..255),
"index(.25,.75), target4x4 pixel(1,2)" (index (.25, .75), target 4x4 pixel
(1, 2)), "c' =2.25, w' =3, lower0.75 and upper3.75" (c' = 2.25, w' = 3, lower
0.75 and upper 3.75), "f(0) =0", "f(3) =191.25", "f(2) =106.25", "f(4) =255"
(space after =), "3825/32 =119.53125", "955/8 =119.375", "33/16 =2.0625",
"1785/16 =111.5625" (space after =), "stored2, display value106.25" (stored 2,
display value 106.25), "/ 1024 =119.53125" (= 119.53125), "native120
against119, ramp120 against119" (native 120 against 119, ramp 120 against
119), "draws112", "draws106" (draws 112, draws 106), "rounds to191",
"bin768, byte round of191.427", "rounds to106", "bin426 and byte round
of106.203" (rounds to 191, bin 768, round of 191.427, rounds to 106, bin 426,
round of 106.203), "exiting0" (exiting 0). Counted as one S2 for the plan.
Two labels: the table column "Native bin" holds a floor expression, not a
bin, so "Native rounding" (N3), and the section title says "implementation
re-review" where the review was of designs, no implementation exists (N4).

The same style pervades the earlier Codex-written sections of both plans
(roughly 69 matching lines in F-246 and 83 in F-247), outside GLM's mandate.
`prose_check.py` does not catch it, so one coordinator sweep is the fix.

## F-247

### Re-pinned citations (all hold)

Every row of the amendment's table was re-read by symbol text on 82d5cfa7:
preview.rs 836, 923, 1113, 1458, 1605, 1653, 143 to 187, serve.rs 2898, 3099,
3130, page.html 805, 849 with handler 3966 to 3970, 6021, 6117, 6866, 7475,
session.rs 1007, 1063, cpu.rs 786, 828, 891, 909, 960, 1196, frame_open.rs
1803, bin/ocelli.sh 70 and 309, each holding the symbol the table names. GLM
is right that pass 1 erred on `frame_open.rs:1194`, which is inside
`burned_in_of`, and the amendment records the correction. The kept citations
colour.rs 425, 433, 449, 519 and lut.rs 456, 798 also hold.

### F-202 sentence (holds)

Both superseded sentences exist by name, the preamble's "(approved, not yet
built)" at line 20 and "F-202 is approved and not built" at line 1235, and the
replacement states the composed, not complete state and that the remote
acceptance rows wait for F-202's completion. `remote_route.rs` (item 17) is
created by F-202's own write set (F-202 plan item 17, AC28), so GLM's open
question 4 resolves: the path is F-202's and arrives with it.

### Evidence path (smell)

Same misattribution as F-246: pass-4 confirmed wording, pass-3 recomputed the
superseded F-246 fixture, neither holds the LINEAR_EXACT correction's
arithmetic. Here the amendment restates the correction's numbers itself and
they recompute exactly (0 and 128, 191.5, coordinate times 1024 = 769.004, bin
769, 191.686 to 192, 191.25 on bin 768 to 191), so the evidence is in the plan
and the citation is the only error. S1, with the worktree-relative sentence.

### Viewer subjects (scope widened without a ruling)

`tools/bench/subjects.json` on 82d5cfa7 carries seven `viewer.*` subjects, the
six AC19 names plus `viewer.video_playback`. The brief asked for the wording
to be checked. The amendment instead widens AC19 to record all seven and
asserts that video playback "rides the same decode and render paths this story
changes". That is an acceptance row's observation set changed by the
implementer, adding an acquisition to a row the operator has deferred, on a
claim not shown: the mask applies to image frames and the video route is
F-241's. S2. The wording fix the brief asked for is "the six named of the
seven viewer subjects", and widening is the lead's call if wanted.

### AC12 two-quantizer sentence (holds)

The added sentence pins AC12's values with both quantizers shown, in the
F-246 table form, and names AC21's 191.5 as an agreeing value. Correct.

### Leftover `worker.mjs` (smell, outside GLM's mandate)

AC14's observation cell (line 1146), the exact write set (line 1265) and the
differential Tests row (line 1412) still name
`examples/folder-viewer/tests/browser/worker.mjs`, which does not exist. Pass 1
flagged this for F-246 only and should have flagged F-247. GLM reported it
rather than exceeding the brief, which was right. S3. The browser rows belong
in `remote-display.mjs` by the same reasoning F-246's amendment used.

### Prose

Collapsed spaces in the F-247 amendment: "centre127.5 width255 maps stored0
to0 and stored128 to128, the half blend is191.5" (centre 127.5 width 255 maps
stored 0 to 0 and stored 128 to 128, the half blend is 191.5), "* 1024 =769.004
to bin769", "* 255 =191.686", "even to192", "rejected191.25 lands on bin768",
"byte191" (= 769.004 to bin 769, = 191.686, even to 192, rejected 191.25 lands
on bin 768, byte 191), "AC21's191.5" (AC21's 191.5). S4. The section title
nit (N1) applies here too.

## Readiness

**F-246: implementation-ready for the native slice once D1 and the prose are
amended.** The fixture now discriminates on both consumers and its numbers are
right. Deferred rows are unchanged from pass 1: the pre-change observation
prerequisite (viewer.first_image, window_step, scroll_rate, resident_memory,
colour_frame, render.first_frame), AC10's measured row, AC9 and every remote
row until F-202 completes, and the exclusive browser slot for integrated rows.

**F-247: implementation-ready for the reader, mask, colour, render and local
route slices once the `worker.mjs` leftovers, the AC19 widening and the
evidence citation are amended and the prose is fixed.** The remote half designs
against the composed F-202 and its rows (AC14, AC15, AC22 remote, AC23 remote,
AC24) wait for F-202's completion. AC19 stays external on an idle host.

F-246: D1 S2 N4 (D: evidence misattributed to pass-3. S: worktree-relative
sentence, collapsed spaces. N: bin-edge sensitivity to name, decode-worker
test in write set, "Native bin" label, "implementation re-review" title.)
F-247: D0 S4 N1 (S: evidence misattributed, AC19 widened without a ruling,
`worker.mjs` leftovers, collapsed spaces. N: title.)
Combined: D1 S6 N5. The D1 arithmetic is settled. Not ready to dispatch until
the evidence citations, F-247's leftovers and AC19 are amended and this pass's
list is reviewed once more, which can be a short bounded pass.
