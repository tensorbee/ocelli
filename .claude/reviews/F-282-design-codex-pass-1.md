# F-282 design review, pass 1

**Reviewed**: round 3 draft, SHA-256
`573ac8a8cea34b49f264fe675a52fd1fba7e47cb04cb86c045b7af1ecf9584ac`.
**Author / reviewer**: GLM drafted the design with prior Claude review
amendments. A separate Codex agent performed this independent review.
**Result**: 0 defects, 0 smells, 0 nitpicks. The bounded design is approvable.

## Source identity and evidence

Read the full plan in `/private/tmp/ocelli-s48-design`, HEAD
`0f6e455843abd6e35ed82b0da1fd1242adba009a`, and checked the actual tick,
marking, encoding, grouping, availability and load-op implementations.
Selected source SHA-256 identities:

| Source | SHA-256 |
|--------|---------|
| `crates/ocelli-render/src/graph.rs` | `e03bcfdb89959b1acd4e11d593cbc0d5c50f9c79e5d06f59cff68341ae232c1b` |
| `crates/ocelli-render/tests/slab.rs` | `7dd1da85c867c64cac1bab3a7d94b795852d253d47c5d5b4ebd7edb7e4b2d3bd` |
| `crates/ocelli-render/tests/raycast.rs` | `ef21d56cc2292239144bb8588329f36c83f8bd1b274173407e349804e069ce8f` |
| `crates/ocelli-render/shaders/labelmap.wgsl` | `21b52191be6afa4f0a7b7633fbe13a3d0dcd0044f2911acfa593674547d9d43e` |
| `crates/ocelli-seg/src/labelmap.rs` | `55445add68287eb3234ef8908897ba6457f31ed7cdbd604108aec57b162ebb00` |

All read and arithmetic commands exited 0. A first read used the nonexistent
`F-282-plan.md` name and exited 1, then discovery located the canonical
`F-282-design.md`. No test, GPU command, browser, mutation or verification
profile ran in this pass. Prior GPU observations in the plan remain prior
author/reviewer receipts, not observations made by this reviewer.

## Acceptance challenged

Challenged the interaction of a permanently unavailable co-viewport with a
third viewport on an unrelated target, rather than assuming dirty flags
imply a drawable pass. The actual `viewport_encodable` requires dirt,
compiled pipeline, GPU slot and the pass-specific staged binding. The
amended predicate therefore avoids the repeated unrelated redraw in AC22,
while a ready dirty viewport can still mark an earlier clean co-viewport
as AC18 requires. In a group of three or more the one-pass marking is
monotone: new marks stay within the texture identity and cannot introduce
a dirty source in an unrelated group.

Also traced the no-encode early return, surface acquisition and the encode
loop. The marking stays after the availability decision. Bound viewports
are excluded in both grouping directions before acquisition, so an acquired
surface's failure cannot propagate dirt through its registered caller view.
Actual encoding rechecks readiness and counts only begun passes. These are
source-level checks of the proposed placement and predicate, not executed
GPU acceptance.

## Verified clean

The two production edits are confined to extending the private marking
predicate and passing `stale_target || grouped` at the existing load-op
call. The grouping iterator and count allocate no collections. Existing
index order, first-encoded-pass tracking and one queue submission remain
usable without a new cache or resource lifetime. The plan names the two
existing count changes and preserves bound exclusions and single-target
load behavior.

Independently recomputed the pair-A f32 staging and shader-order mean with
Python `struct` rounding at each operation. The staged bits are
`0x44E7C30D` and `0x44E7C30E`. Their mean rounds to `0x44E7C30E`.
The individual normalized displays are 0.0361328125 and 0.04833984375,
and the mean yields 0.04833984375. Independently computed AC24's ideal
normalized result as `0x3F646464`, 0.8921568393707275, and the two ray
results as 0.3921568691730499 and 0.5882353186607361. The plan explicitly
separates this ideal arithmetic from its prior GPU two-ULP receipt.

The actual labelmap shader discards only outside the grid, the presenter
writes alpha-zero background texels, and the actual pipeline has no blend
state with all channels enabled. The plan correctly acknowledges replacement
inside the grid and preservation only outside it. Read the installed
cornerstone ContextPool draw selection and label-zero opacity source in the
canonical checkout. The proposed alpha-compositing follow-up is separate
from this design's acceptance.

## Findings and limits

No new defect, smell or nitpick recorded. The plan explicitly identifies
two unproved combinations: a stale stack with no compiled pipeline during
a fusion-only frame, and the grouped load-op effect outside a narrower
overlay grid. This review does not turn either into established acceptance.
The existing 16-pair matrix, dirty-flag route controls, recovery, unavailable
co-viewport and two-slab withdrawal give concrete discriminators for the
changes this plan claims to establish. Implementation must execute them
and the stated mutation controls before acceptance.

No operator question remains in this draft. The proposed overlay follow-up
still needs normal backlog allocation by the coordinator. No patient data,
corpus data or F-273 plan was opened. No plan/product edit, staging or commit
was performed by this reviewer.
