# F-241 final benchmark independent review, pass 3

Exact reviewed tree `dc002c475ed8044841737a0a4e5310e6ee178fee`, over pass2 `cf58c7dc876dbab1163cd41003fcb2b436cdd769`. Production source is approvable within this bounded source-review scope. 0 remaining production defects, 2 smaller test issues, 0 nitpicks. The test issues must be corrected before a clean merge verdict.

## Qualification repair

The only production delta from pass2 is `tools/bench/src/comparison_video.mjs:617`. First-frame trials now require identity0 and finite nonnegative elapsed time. Wrong integer identities remain in raw trial rows without values and receive named misses. Collection summary therefore remains invalid rather than inventing a first-frame figure. The underlying physical first-commit wait was not changed and does not wait for the identity to become correct.

Independent actual collector CPU probe with labelled identity11 produces2 misses, both cells invalid and both raw trial identities11. Four independent qualification cases (identity0/time0, identity11/time7, identity0/time-1, identity0/timeNaN) pass on both sides with correct measured/invalid states. Own exit0. These inputs are explicitly fake and establish no timing or performance result.

## Smaller test issues at this exact tree

1. `tools/bench/tests/comparison_video_test.mjs:330` still calls initial identity7 on Ocelli and9 on cornerstone valid and expects medians10/12. Those are now correctly invalid under the repaired production contract. The valid-shape preservation test should use initial identity0 on both sides. The new separate wrong-integer test already covers invalid classification.
2. `tools/bench/tests/comparison_video_test.mjs:382` asserts the old generic cause exactly. Update to the new cause that names identity0 and nonnegative elapsed time.

These are stale test assertions following a valid contract correction, not new product defects or a reason to weaken qualification.

## Entire repaired seam

Pass1's five production findings remain repaired: real async probe acquisition/disposal, independent browser/native cleanup and primary-error retention, post-wrap digest publication with generator provenance preserved, two-workload pool coexistence with early unrelated-entry refusal, and current-opening physical-first-commit ownership. Pass2's wrong-initial-integer finding is now also repaired. Cross-lane fixture digest fields and exact test census registrations remain present. The source delta from cf58 is exactly two paths, the qualification branch and its new wrong-frame CPU control, verified through immutable Git objects.

On the extracted frozen source, seven scoped Node suites report75 tests,73 pass,2 fail,0 skips, own exit1. The only failures are the two stale assertions above. AST-only real producer controls remain4/4, own exit0. The actual reference esbuild positive/invalid-export negative and serialized page helper controls remain passing. This review does not reinterpret incidental test-runner durations as measurements.

No shared source, tests or canonical documentation was edited. No browser, GPU, Cargo, sampler, RSS/HWM/performance acquisition, security suite or broad gate ran. No tolerance, baseline, threshold or gate changed. Parent's separately reported browser functional results are not counted as independent evidence. Approval of production source here does not complete deferred measurements, the sprint gate or the full sprint review.
