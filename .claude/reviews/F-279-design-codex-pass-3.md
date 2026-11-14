# F-279 design review, pass 3

**Reviewed**: final operator and story-wording reconciliation, SHA-256
`04a665b88b4a37d9b36fbbaae8d4c784fd204d2cd474bb871efc251121bb209a`.
**Reviewer**: separate Codex reviewer, independent of the coordinator edits.
**Result**: 0 defects, 0 smells, 1 carried nonblocking nitpick in this
bounded confirmation.

## Decision reconciliation

The operator confirms color region windowing using the pinned cornerstone
luminance behavior and Ocelli's existing region centre/width rule. Color
alone is not a refusal. The current BACKLOG row agrees. The plan's opening
quote is now explicitly the historical original row at 0f6e4558, before the
2026-11-14 operator decision. It no longer claims the old color refusal is
the current story requirement. The named GPU-reference and ICC differences
remain explicit rather than being silently claimed as matched behavior.

Re-read the checked shape arithmetic and adjacent actual-target acceptance
mapping from pass 2. Both plain and cached commits still require overflow
refusal before staging, published valid/refuse/retry sequences and ticket
consumption observations. The actual wasm exports and public bulk adapter
remain required, as do both grownLen/META fixture corrections, the agreeing
32-byte 2 by 4 native fixture, retained 0 by 0 empty case and matching
4096 by 4096 64 MiB case. Operator wording does not establish any of those
implementation observations or remove their owner.

## Carried nitpick

N1 from pass 2 remains. Approach 11 still cites stale ranges for the cache
tests. The actual frame_bytes_is_the_allocated_buffer test starts at 86,
with its short frame at 92, and displaced_and_refused_are_not_evicted starts
at 237, with its 251-byte frame at 265. The intended test behavior and
matching-shape replacement remain clear. Prefer names to stale ranges.
This does not block implementation.

## Limits

This pass confirms the decision and wording edits and checks retained
acceptance adjacency. It does not rerun pass 1's cornerstone execution,
pass 2's arithmetic probe, or recertify all historical prose. No new material
operator question remains in this reviewed reconciliation. No product test,
wasm build, browser draw, GPU, mutation or verification profile ran.
Read-only focused inspections exited 0. No patient data, corpus data or
F-273 plan was opened. No plan/product edit, staging or commit occurred.
