# F-241 Part 10 browser composition wave A, pass 2

Accepted bounded composition wave. Zero defects, zero smells, zero nitpicks.

Reviewed tree `9b0e70a820e3895b6cb42ee7acb99d4393c46665` against candidate
`f4d50350812b741b46a52599dc745e26daa728c5`. The accepted CPU base is
`6e7d9351267e240a9e2f65d79d3293614c1b17ff`. Both independent reviews are
clean. The sole wave delta against that CPU base is `browser/video.mjs`.
The ESLint configuration is restored and Buffer is explicitly imported.

## Closure and actual verification

The new frame reads now follow a qualified publication witness: expected
worker presented index and producer revision, equal worker/DOM extent and
hash, and opaque pixels. This applies before embedded identity reads for
single, triple and diagnostic inputs, and to cropped and fresh-load
presentations. Original standing assertions remain intact.

A test-only wrapper suppresses one actual first blit without throwing. The
real native show succeeds at index zero and revision two, while worker and
DOM hashes agree on a transparent bitmap. The witness rejects opacity.
Disabling that check makes the negative fail by accepting the transparent
bitmap. GLM restored the exact source and reran green. Earlier argument and
closed-source harness errors are separate diagnostics, not mutation proof.

Root independently ran syntax validation and the entire browser suite with
Node 26.6.0 and Chrome 157.0.8103.52. Both own exits are zero. All 32 checks
pass: 25 standing checks and seven wave A checks. Source, compiled core and
wasm hashes remain unchanged before and after. No new wasm build is claimed.
GLM separately records lint and normal staged guards passing.

The native instance route shows all 60 embedded identities for single,
three-fragment and diagnostic inputs. Cropped-SPS metadata and publication
are checked separately. The standing AC12 plane comparison is byte-exact.
The new embedded-code comparisons do not claim full RGBA byte equality.

All four fixture outputs remain byte-identical to the independently parsed
pydicom fixtures, with correct declarations, UV length, padding and fragments.
Evidence labels and checkpoint metadata are corrected. Empty input proves
native refusal 20 followed by a fresh valid load, not retained-source or
same-canvas replacement recovery.

## Remaining boundary

Wave B still owes held support/copy races, invalid newer inputs, nonzero
sample-three republication without a recovery decode, lifecycle/range and
delayed adoption controls, stale show/resize fencing and the separate
post-selection interleaving witness. Runtime performance rows remain
deferred. Remaining library/folder work, full feature verification and
integration are open. This review approves no whole-feature completion or
merge.
