# F-270 geometry amendment review, pass 1

Reviewed 2026-11-15. Bounded design confirmation only.

**Author**: root Codex coordinator. **Reviewer**: independent Codex agent
`/root/review_f241_identity`, author of the independent decoder checkpoint
pass 2 report, with no F-270 product or design authorship.

**Result**: 0 defects, 0 smells, 0 nitpicks. Approved for implementation.
This confirms the design response to checkpoint pass 2 D1 to D3. It does
not close their implementation findings or approve the checkpoint or story.

## Identity and evidence boundary

Reviewed the appended section "Lead amendment after decoder checkpoint
review pass 2" in the existing worker plan
`/private/tmp/ocelli-s48-f270/.claude/plans/F-270-design.md`, SHA-256
`d63b1f1a64f2bf1f50a73bd46ebfe9fa482da01d8bcb51cf2759acbe96a6b06e`.
The full earlier plan was read for the preceding checkpoint review. Now
independently checked that the new plan is an append-only extension of
its exact previously reviewed bytes.

The unchanged staged source remains tree
`20f9138023563094e2cdacae9b62c48de06ecd7f`, base
`bcb40b67de72f7682c7499105e0a81e369389726`. Read-only complete index and
tree listings still match. The plan is the sole intentionally unstaged
path. No product or index mutation occurred.

The preceding canonical checkpoint report has SHA-256
`ceeb5833d36c9990877bf7671a71d88577fd0e38df59c8af182572c36b05cdf6`.
Its native, actual-base and actual wasm32 observations are earlier runtime
evidence, not reruns in this design-only pass. The current pass reread the
amendment and relevant downstream source shifts, casts and consumers. No
runtime test, browser, GPU, timing or nested agent ran.

## D1 design assessment

Rejecting decomposition counts above 32 before layout, precinct and wavelet
geometry follows the T.800 (06/2019) Table A.15 field range verified in the
checkpoint. It gives a bounded reason for refusing 33, 64 and 255 without
pretending every malformed stream is detectable. Requiring the refusal
before every calculation whose proof relies on that bound prevents moving
the observed native panic into a later signed helper.

The unsigned ceiling helper's proposed contract is mathematically sound
for every value of its declared unsigned type. Zero maps to zero. For a
nonzero n and exponent at least the type width, the mathematical divisor
is greater than n, so the ceiling is one. Below that width, division with
a remainder-based increment can compute the ceiling without forming the
overflow-prone numerator n plus divisor minus one. At exponent zero the
divisor is one and the remainder is zero, including at the maximum integer.
Thus the same semantics handle native width boundaries, wasm32 exponent
32 and maximal inputs without masking a shift or saturating the result.

The downstream proof is also feasible within the stated decode scope.
The actual reference-grid coordinates originate in SIZ's u32 fields.
For validated levels 1 through 32, `b15_domain_start`'s offset power is at
most 2^31, its signed numerator lies within i64, and `ceil_div_i64`'s
positive denominator is at most 2^32. These fit on both targets because
they use i64, rather than target-sized signed arithmetic. Level zero does
not enter the detail-band loop. The implementation review must establish
that all reached inputs and call paths satisfy these ranges before relying
on them. Merely fixing the first unsigned shift would not supply that proof.

The permanent native width-minus-one, width and width-plus-one controls,
including zero and maximum values, target both unsafe shifting and numerator
overflow. Public matching-QCD controls and the actual wasm32 Node replay
challenge the real caller rather than just a copied formula. The 32 case
requires a defined result, while out-of-range counts require refusal before
geometry. The plan correctly labels the edited streams as robustness inputs
whose complete validity has not been established. It does not require an
invented successful decode of their retained packet bodies.

The mutation and restoration requirement makes the new guard or helper
observable in a permanent control. The final repair review must inspect the
actual mutated site and semantic failure, with baseline and restored green
runs. A compiler error or a test that already fails cannot satisfy it.

## D2 and D3 design assessment

The lint amendment correctly attributes both test denials to earlier F-270
work, while preserving their absence at the true repository base. Fallible
fixture reads and checked truncation access preserve the tests' meaning
without suppressions. Requiring all-target clippy on the whole feature union
prevents a clean repair-only subset from hiding those additions.

The factual corrections match the checkpoint's independent M3 observation:
the even 1x1 control is useful positive geometry coverage, while the varied
1x2 case rejects skipping headers for all-empty detail bands. Keeping both
assertions and correcting their descriptions avoids changing expected
behavior to rescue an inaccurate coverage claim. For y-domain `[64,66)` at
exponent one, the upper endpoint is exactly 33. The amendment repairs the
stated domain while leaving the qualified source, fixture bytes and numeric
expectations intact.

## Disposition and handoff

No material design ambiguity was found. The proposal stays within the
existing parser and geometry providers, test files and provenance records.
It adds no public API, tolerance, size budget, decoder replacement or general
malformed-input safety claim. Its explicit final gates and fresh independent
checkpoint review preserve the distinction between a selected repair and
observed implementation acceptance.

GLM implements the amendment. A fresh reviewer must inspect exact guard
placement, shared-helper arithmetic, downstream range proofs, meaningful
permanent mutations, actual wasm32 results, lint fixes and truthful comments.
Checkpoint pass 2's three implementation findings remain open until then.
The final matrix record, marker-only catalogue, AC12 timing, full feature
verification and integration remain separately open.

Only this canonical report was written. No patient data, corpus/data,
F-273 plan or forbidden source was opened. No staging, commit or push ran.
