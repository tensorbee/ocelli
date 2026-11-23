# F-246 and F-247 design re-review, independent pass 3

Read-only pass on 2026-11-20 by the pass-1 and pass-2 reviewer (Claude, Fable
5.1), bounded to GLM's second amendment round, tree ddaae8c8 over the pass-2
tree 4d9a9ea1. Only the two plans differ (F-246 +52/-36, F-247 +41/-23). Git
plumbing and reads only, nothing built or run. GLM's handoff table at the tail
of `/private/tmp/S48-plans2-GLM/run.log` was read whole.

## Each pass-2 finding, as it now stands

- **F-246 D1, evidence misattributed to pass-3.** Closed. The section now
  names its own earlier pass-3 citation as superseded, says why, and cites
  `F-246-F-247-mask-fixture-arithmetic-codex-pass-1.md` and `-pass-2.md`.
- **F-246 S1 and F-247 S1, worktree-relative sentence.** Closed. Replaced by
  host-independent anchors, checked below.
- **F-246 S2 and F-247 S4, collapsed spaces.** Closed inside the amendments.
  Every token pass 2 listed is spaced correctly in the diff. A mechanical
  scan of the two 2026-11-20 sections (F-246 lines 8 to 156, F-247 lines 27 to
  144 on ddaae8c8) finds no remaining letter-digit or `=digit` collapse. The
  only hits are `floor(120.03125)` style expressions and "binary32", which
  are correct as written.
- **F-247 S2, AC19 widened.** Withdrawn in the amendment's own voice, with the
  reason, and the cell now reads "over the six named of the seven viewer
  subjects". Widening is left as the lead's call. Closed.
- **F-247 S3, leftover `worker.mjs`.** A new named supersession covers AC14's
  cell (line 1166), the round-3 write-set paths (line 1285) and the Tests
  differential row (line 1432), all still present as the convention requires,
  pointing at `tests/browser/remote-display.mjs`. Closed.
- **F-246 N1 to N4, F-247 N1.** The bin-edge sentence is added and its
  arithmetic is right (coordinate 15/32, times 1024 exactly 480.0, lower edge
  of bin 480, a one-ulp loss reads bin 479 and byte 119). The
  `decode-worker.test.ts` entry is dropped as a named supersession. The column
  is "Native rounding". Both sections are retitled "Lead amendment after the
  design re-review, 2026-11-20" and record both pass verdicts. Closed.

Added lines contain no em-dash and no semicolon. No approved decision,
acceptance value, tolerance or write-set file changed beyond the named items.

## The anchors and the two review files

`git ls-files -s` in the canonical sprint index lists
`.claude/reviews/F-246-F-247-mask-fixture-arithmetic-codex-pass-1.md` as blob
8a3c6762 and `...-pass-2.md` as blob de718ee3, and the current index tree
a7ebf5c6 holds both. Tree 5d0480c2 holds pass-1 only, exactly as the plans
state, because pass-2 was staged after that tree was written. Blob de718ee3
resolves to the pass-2 review text. Neither file is in ddaae8c8, 4d9a9ea1 or
the composition 82d5cfa7, so the plans' sentence "carried into the
composition by the coordinator" is a real obligation, not yet met. GLM's open
question 1 is answered: there is no inconsistency, the two anchors describe
two moments of the same index. Blob ids are the right host-independent
anchors for this, and no re-anchoring is needed when the index tree moves.

## The coordinator's remaining collapsed tokens

All of them sit outside GLM's amendment. "centre127.5 width255", "stored0
to0 and stored128 to128", "centre128 width256 mapped128 to127.5" and
"result191, not192" are F-246 lines 158 to 161 and F-247 lines 271 to 274,
inside `## Coordinator fixture arithmetic correction, 2026-11-18`, which
follows the 2026-11-20 section in F-246 and the two round amendments in
F-247. The remaining hits are AC rows: F-246 AC1 (line 451) and AC12 (line
462), F-247 AC21 (line 1173). These are the older Codex-written sections the
pass-2 report assigned to the one coordinator sweep, and GLM was right to
leave them. The sweep is owed, is prose only, and does not block dispatch.

## Readiness

**F-246 is implementation-ready as staged on ddaae8c8.** Nothing in the
amendments blocks dispatch. Two coordinator actions ride alongside, not
ahead: carry the two arithmetic reviews into the composition so the citations
resolve there, and the prose sweep of the older sections. Deferred rows,
unchanged: the pre-change observation prerequisite (viewer.first_image,
window_step, scroll_rate, resident_memory, colour_frame, render.first_frame),
which the plan says must be measured before CPU sampling changes, AC10's
measured row, AC9 and the remote rows until F-202 completes, and the
exclusive browser slot for every integrated row.

**F-247 is implementation-ready as staged on ddaae8c8** for the reader
repair, mask type, colour conversion, render consumer and local route slices,
with the same two coordinator actions alongside. The remote half designs
against the composed F-202 and its rows (AC14, AC15, AC22 remote, AC23
remote, AC24) wait for F-202's completion. AC19 stays external on an idle
host over the six named subjects. AC12's values are pinned with both
quantizers shown when written.

F-246: D0 S0 N0 in the amendments. Owed outside them: the carry of the two
arithmetic reviews into the composition, and the prose sweep of the 2026-11-18
section and AC rows.
F-247: D0 S0 N0 in the amendments. Same two items owed outside them.
Combined: D0 S0 N0. Both plans may be dispatched for implementation.
