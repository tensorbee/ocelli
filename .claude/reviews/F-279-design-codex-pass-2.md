# F-279 design review, Codex pass 2

**Reviewed**: coordinator's shape-admission and boundary-evidence repair in
`/private/tmp/ocelli-s48-design`, based on
`0f6e455843abd6e35ed82b0da1fd1242adba009a`.
Final plan SHA-256:
`40c3443131b05dfd4f916a5ec7dcd2d82d1ffb0c3caabb81ab06b376d0bf5ec0`.
**Author / reviewer**: Codex coordinator authored the repair. A separate
Codex review agent independently reviewed it and made no plan edits.
**Result**: 0 defects, 0 smells, 1 carried nitpick. Pass 1 D1, D2 and S1 are
closed at the design level. This is bounded repair review, not completed
acceptance or design approval.

## Acceptance challenged

AC9 was replayed against the overflow extent, existing native success
fixtures, actual wasm export signatures and both memory-growth consumers.
The published-frame refusal and retry sequence was checked for both plain
and cached commit routes. This challenges unchanged consumers of the new
shared admission guard, including the second memory-growth write that the
first target-suite description did not explicitly enumerate.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| Read Approach 8, AC9 and Verification | Final plan hash above | Now | 0. Checked products precede `remember_frame`, target and lifecycle controls are explicit |
| Read `session.rs` commit paths and tests | Product HEAD above, native tests around 1650 to 1730 | Now | 0. Existing 2 by 4 success uses four bytes, and empty 0 by 0 success is independently covered |
| Read `boundary.wasm.test.ts` exports and fixtures | Product HEAD above, lines 409 to 510 | Now | 0. Eight-byte, zero-byte, 64 MiB and both grownLen/META sites require the stated dispositions |
| Read named cache and volume fixtures | `image_cache.rs` and `construct.rs` at product HEAD | Now | 0. Named malformed fixtures and retained behavior agree with the repair approach, despite carried stale line citations |
| Independent Python integer calculations | Literal extents and byte counts below | Now | 0. Overflow and agreeing replacement dimensions recomputed |

Both dimensions 2147483648 give 4611686018427387904 pixels. Four times
that count is 18446744073709551616 and twelve times it is
55340232221128654848, both exceeding u64. The new checked products return
Shape rather than comparing a wrapped zero. The counterexample needs no
large allocation.

The replacement fixture counts are correct: 2 by 4 monochrome f32 needs
32 bytes, two monochrome pixels need 8 bytes, 0 by 0 needs zero bytes, and
4096 by 4096 needs 67,108,864 bytes. The boundary file has two independent
grownLen/META success writes, in its address-reuse and copied-state/ring
tests. The final plan names both. The cache budget refusal replacement
10 by 13 at 16 bits needs 260 bytes, which agrees with its shape and still
exceeds the 250-byte budget.

## Defects

None in the repair.

## Smells

None in the repair.

## Nitpicks

N1 is carried from pass 1. Approach 11 still gives stale line ranges for
the two named `image_cache.rs` tests. `frame_bytes_is_the_allocated_buffer`
starts at line 86 and constructs the short frame at line 92.
`displaced_and_refused_are_not_evicted` starts at line 237 and constructs
the 251-byte frame at line 265. The test names and repair semantics remain
clear. Prefer those stable names to the incorrect ranges. This does not
block implementation.

## Verified clean

Checked u64 byte arithmetic closes the wrap-to-zero and panic cases before
frame staging. AC9 now checks both fresh refusal and refusal after a usable
published frame, including metadata, samples, generation, cache visibility,
visible output, ticket consumption and a valid retry. The target suite must
repeat overflow and publication sequences through generated wasm exports and
the public bulk adapter for both commit routes. Its explicit wasm-pack build
and boundary Vitest commands are named. Native counters cannot substitute
for the stated actual-output observation.

The fixture dispositions preserve allocation refusal, address reuse with a
new ticket, memory growth, independent copied state/ring ownership and the
inclusive 64 MiB limit. The existing native 0 by 0 no-op remains covered.
The boundary test file joins the write set and its writer is serialized.

## Limitations and handoff

No product code changed during this review. No native test, built wasm
suite, browser draw, mutation or verification profile was executed. The
arithmetic probe checks the proposed algorithm and fixture sizes. It is not
evidence that an unimplemented guard has already passed.

This pass does not repeat pass 1's cornerstone colour-function execution or
recertify unrelated ICC and colour-region claims. The operator's colour
scope question still requires the coordinator's consolidated decision
reconciliation before approval. No material question or external acceptance
is settled by this report. No patient data or F-273 plan was opened. No
staging or commits were performed.
