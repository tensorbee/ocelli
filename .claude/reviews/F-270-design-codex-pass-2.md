# F-270 design review, pass 2

**Reviewed**: coordinator repair, SHA-256
`a73bd202093f1debad667f6188e379fa67bdd6928ee511462f7b9f256508c5aa`.
**Reviewer**: separate Codex reviewer, independent of the coordinator repair.
**Result**: 0 defects, 0 smells, 0 nitpicks in this bounded repair review.

Pass 1 D1 is resolved. The surviving zero-detection recommendation is gone.
The selected recommendation records 2,669 pixel-changing successes among
2,671 marker cases on the six legal fixtures, total XOR refusals 2,695 of
6,251 with the heuristic, and 29 of 360 legal encodes rejected. It explicitly
preserves the lost partial damage detector as well as compatibility benefit.
The top-level decision selects removal of both check and counter. Rejected
keep/raise alternatives are historical rather than pending choices.

Rechecked the adjacent AC17, approach item 12 and published-test disposition.
The selected path keeps BYTEIN fill, removes its counter and sole consumer,
and rewrites the published test to the one-byte / appended FF-FF / appended
FF-90 equality triple, with a zero-fill mutation. Structural refusals and
provenance updates remain required. No new material operator question is
introduced by the surviving historical option text.

The catalogue arithmetic remains consistent: 3,158 + 10 + 2 = 3,170,
2,669 + 2 = 2,671, and 26 + 2,671 - 2 = 2,695. Legal-input frequencies
sum to 360, with 6 + 17 + 4 + 2 = 29 above threshold 2 and 4 + 2 = 6 above
threshold 14. These are arithmetic checks of recorded review measurements,
not a new catalogue execution or an independent reproduction of those
measurements. The correctness rerun and post-fix pins remain implementation
evidence, as the plan states.

Read-only source inspection only. A helper read of the pass 1 report from
the design worktree found no file there. The report is in the canonical
checkout. The focused subsequent plan reads exited 0. No tests, browser,
GPU, source mutation, staging or commit occurred. No patient data, corpus
data or F-273 plan was opened.
