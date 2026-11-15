# F-271 implementation review, Codex pass 2

**Reviewed**: staged tree `efb1360bb8b80396e4243b987e01c751593a2b04` in `/private/tmp/ocelli-s48-f271`, HEAD/base `bcb40b67de72f7682c7499105e0a81e369389726`, full 14-path union, no unstaged tracked changes.

**Author / reviewer**: GLM authored implementation and repairs. The coordinator supplied bounded arithmetic and prose feedback. This independent Codex reviewer authored the prior implementation review and earlier design reviews, not the implementation or these repairs. Coordinator checks remain separately attributable.

**Result**: **0 defects, 0 smells, 0 nitpicks**. Clean bounded implementation review. This does not complete feature verification or approve the sprint.

Approved plan SHA-256: `42f0a4d5f59431ffb6810ec2a1d203fed892130ce2c03ac6c8689ba13fd25b3a`. Final example SHA-256: `725f73bb5e34ffa7181be11ae9d8ba014d737bd9b6118b5d280dd125c1d94045`. Retained TSV SHA-256: `af467fe75b25b890f364efd3b8c2ed3c18ac6d87e21ccae2a2f924ec1c9d6db3`.

## Acceptance challenged

AC4 was replayed through the actual production assertion using the original call-through TRANSICC wrapper. It preserves real replies except Adobe device-green bounded blue becomes 100, preserving the expected Adobe-red locations. The repaired instrument returns exit 1 before publishing a table. An adjacent wrapper supplies NaN at that same bounded channel and gets a named nonfinite-observation refusal. Both wrappers still execute the real installed tool for the underlying replies. A subsequent normal run returns exit 0 and reproduces the retained table exactly.

The permanent larger-gap controls exercise the same `assert_bounded_maximum` helper called by `assert_fingerprints`, rather than a detached test surrogate. In an isolated copy of the final source, I replaced the global maximum reduction with the original expected-value presence semantics while retaining the same test inputs. The same ten tests changed from 0 to 101, with both larger-gap controls failing. Restoring the exact source returned exit 0. The negative controls therefore distinguish the previous wrong behavior, and the real wrapper connects that helper to the executed program.

AC1's auxiliary colourant bound was checked separately from the normative exact inverse-bit check. AC2 was exercised on both correct generated type pages in fresh feature-off and feature-on documentation directories. AC6's alternative Little CMS conclusion was independently recounted from the raw retained data rather than inferred from its comment. AC8's matrix residual prose was checked against the explicit printed operands with an independent exact-rational Gaussian-elimination calculation.

## Evidence

| Command or selected case | Source/input | Own execution or prior evidence | Exit and observation |
|---|---|---|---|
| `git diff --cached --exit-code efb1360bb8b80396e4243b987e01c751593a2b04` and `git diff --exit-code` | Full index and tracked working tree | Own, before and after review | Both 0, exact supplied staged tree and no unstaged tracked difference |
| `git diff --name-status ac7ecaeda719973dc43c72c45db5e6f862271030 efb1360bb8b80396e4243b987e01c751593a2b04` | Previous and current frozen trees | Own | 0, exactly example and LLD changed. The remaining 12 paths are byte-identical to pass 1 |
| `bin/ocelli.sh cargo run -p ocelli-pixel --features icc-instrument --example verify_icc_inverse` | Final source, actual host tool | Own, twice | Both 0. Fresh and post-challenge recovered TSVs compare equal to retained TSV, both SHA-256 above |
| Same actual instrument with original larger-gap TRANSICC wrapper | Real underlying tool, only bounded Adobe-green blue changed to 100 | Own | 1, `the bounded maximum is 100.0000000000, wanted 0.3534772098`, before table publication |
| Same actual instrument with adjacent NaN wrapper | Real underlying tool, same bounded channel becomes NaN | Own | 1, `nonfinite bounded observation at adobe 8 device-green channel 2`, before table publication |
| `cargo test -p ocelli-pixel --features icc-instrument --example verify_icc_inverse` | Permanent six truth tests and four maximum controls | Own | 0, ten passed |
| Isolated final-source example test, then presence-only reduction mutation, then exact restore | Same permanent inputs and production helper | Own | 0, then 101 with two larger-gap tests red, then 0 with ten passed |
| `bin/ocelli.sh test ocelli-pixel` | Default feature and all selected pixel integration suites | Own | 0 |
| `bin/ocelli.sh test ocelli-pixel --features icc-instrument` | Featured identity and fixtures plus pixel integration suites | Own | 0, including 29 unit tests and 17 ICC fixture tests |
| Fresh `cargo doc -p ocelli-pixel --no-deps` off and with `--features icc-instrument` | Separate scratch target directories | Own | Both 0. Correct `icc/struct.IccProfile.html` and `icc/struct.IccTransform.html` anchors absent off and present on |
| Generator imported with output root redirected to scratch | Six profiles | Own | 0, all six generated bytes equal committed fixtures, five 312-byte files and one 360-byte file |
| Independent TSV reduction | Display decimals round-tripped to f32 before distance comparison | Own | 0, 30 shipped-closer channels, 89 derived-closer, 277 equal. Largest shipped advantage `3.0517578125e-5`, below `5e-5`. Actual bounded maximum `0.35347720980644226` at Adobe device-red green |
| Independent exact-rational printed-matrix calculation | Printed A.7, B.2 adaptation and B.2 colourants | Own | 0, maximum consistency residual `2.05911607210627e-15`, below `3e-15`. This is a new calculation, not a replacement of the historical f64 measurement |
| Tool hash, lockfile and wasm normal/feature graph inspection | Host binary and final manifests | Own | Tool SHA-256 `8b54599cdced07536b7a8b882a2a63b508d42351b02433ac33ad244697d8c3eb`, unchanged. No lcms in lockfile or normal tree and no `icc-instrument` in normal wasm feature graph |
| Broader workspace gate, clippy and author repeated/concurrent runs | Worker progress and coordinator verification | Prior or coordinator-owned | Not counted as my execution. Root runs final feature verification separately |

`git write-tree` could not create index.lock under this review sandbox. That failed setup command supplies no source mutation or approval evidence. The successful exact index-to-existing-tree diff above supplies a read-only identity check. No staging or commit occurred.

Own receipts: `/private/tmp/F271-codex-pass2*.log`, normal and recovered `.tsv` files, and `/private/tmp/F271-codex-pass2-controls/`. The isolated source was restored byte-identically to its saved final copy. Mutation output records 8 passed and exactly the two larger-gap controls failed.

## Prior findings closed

### D1, actual bounded maximum

Closed. The helper iterates every bounded channel, rejects nonfinite differences, reduces the actual global maximum, checks its printed ten-decimal value, then requires exactly both expected maximum locations with no extra location at that printed maximum. `assert_fingerprints` first requires all 132 rows and both tool replies per row, so the helper's optional-row shape does not bypass missing-reference refusal in the actual caller. Permanent different-primary, different-profile and nonfinite controls are discriminating. The real original trigger and adjacent nonfinite trigger now refuse, followed by successful recovery.

### D2, auxiliary precision prose

Closed. Source and LLD explicitly call the colourant comparison an auxiliary absolute `1e-9` bound, not twelve-decimal equality. The unchanged exact candidate inverse f32 bit checks remain the normative AC1 check. The misleading claims about every f32 spacing or unbounded construction error are absent. No product comparison tolerance was changed.

### D3, product refactor accounting

Closed. The LLD now describes the actual `icc.rs` parser-body and linear-row refactors and the feature-gated entry points. It no longer claims no product file changed. The parser, constant, encode, clip, refusal behavior and row arithmetic source are identical to the already reviewed pass-1 product bytes. The final two-file repair delta does not change them. Default and featured pixel suites pass in this review.

### D4, printed consistency operands

Closed. The LLD identifies the inverse of printed B.2 colourants versus printed A.7 multiplied by inverse printed B.2 adaptation. It separates this printed-note consistency from the primaries-derived candidate's materially larger differences and from the 0.8950-versus-0.8951 Bradford observation. The independent exact-rational calculation above confirms the claimed sub-3e-15 consistency without copying the author's inverse helper. The `2.220e-15` sentence is explicitly historical design-round evidence, not this run's measured value.

### D5, alternative rule outcome

Closed. The comment says the Little CMS agreement rule returns KEEP on the retained run and describes its predicate correctly. The independent raw-table recount confirms 30 shipped-closer and 89 derived-closer channels, with all shipped advantages below the printed tool resolution. This alternative remains a demonstration, while R1 continues to decide from candidate-independent truth in preclip linear light.

### N1, truth-test counts

Closed. Comments now state twenty derived plus one shipped or tie in the 21-entry arrays. Arrays and their intended policy rejection remain unchanged. All six decision truth tests pass.

## Verified clean

This is a review of the full staged union. The only repair changes after pass 1 are the final helper, its permanent controls, the related comments and LLD corrections. The remaining twelve staged paths were rechecked against the prior reviewed tree and are unchanged, including the product provider, manifests, test gate, six fixture bytes, fixture regression, generator and retained TSV. The prior report preserves the detailed default parser and unchanged-consumer analysis. This pass re-exercised default and featured consumers, both public feature boundaries and fixture generation rather than treating byte identity alone as fresh runtime evidence.

The instrument still measures both candidates through the production `ColorTransform` route and obtains preclip values from the feature-gated shared production rows. It carries no duplicate instrument-side profile matrix product. The feature remains off by default and named by its example. The gate preserves workspace tests and adds the featured clippy, pixel tests and example truth/guard tests. Its measurement is still a separate host observation.

The retained measurement is unchanged, including KEEP, exact inverse bits, both candidates, the Adobe D14 row and reconstructed-row disclosure. Normal and recovered runs are byte-identical to the accepted table. The final LLD updates contributor/date and accurately accounts for the shared parser and row extraction. README, Use and More still describe the same supported matrix/TRC subset and contain no affected matrix-specific promise requiring a KEEP edit.

I opened no Little CMS source, prohibited project, patient data, corpus/data or restricted F-273 plan. Root's ignored corpus link was not used by this review. No GPU or browser work was performed.

## Acceptance and handoff

AC1 through AC4 and AC6 through AC9 have no remaining substantive implementation finding in this bounded pass. AC5 and AC7 are adoption-only and not selected by KEEP. The native non-ICC and featured regressions under AC10 pass here. The original report remains intact, preserving the previously failed guard and prose claims.

Final feature-profile verification at the integration tree, release and wasm budgets, viewer/browser, oracle and corpus evidence remain coordinator obligations. No full gate profile or story completion is inferred from this clean review. If product stage 4, instrument inputs or the retained measurement changes, its evidence must be refreshed. The author worktree index and tracked bytes remain at the supplied tree.
