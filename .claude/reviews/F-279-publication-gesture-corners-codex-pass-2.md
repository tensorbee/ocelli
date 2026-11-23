# F-279 publication, gesture and corners review, pass2

Verdict: 0 defects, 0 smells, 1 naming nit. All prior3D/1S findings close in this bounded repair. No feature completion or merge approval.

Reviewed frozen full tree `79a06f05c268b844c6ff26e5f4e933d414c03825` against `ba5d567e239ffdeb8abd2036f4a0f9ad299a592a`. Exactly three paths change: page.html, page-region.test.ts and boundary.wasm.test.ts. Previous corners/window/browser, docs, typed globals and catalogue source conclusions carry over unchanged. No moving worktree edits were substituted.

## Closed findings

D1 closes. The cached built-WASM arm explicitly enables a4096byte budget before admission. Its known16byte baseline and48byte RGB fit. The uncached route retains its distinct semantics.

D2 closes. Every new frameResident call uses the actual public options object with index, epoch, content and dimensions, rather than positional arguments. Thus the cache checks query the intended committed identities. Original content1 remains resident after rejected content2, and the final valid content4 becomes resident.

D3 closes. The fixture exposes and calls actual publishCpuColor(1) for the RGB positive, preserving its exact center-pixel10/20/30/255 expectation. Initial mono publication now requires actual nonzero color-channel content, rather than accepting only an allocated output buffer. The baseline's four distinct source values are followed by a deliberately different all43 mono retry, whose physical blit must change. Malformed replacement cases compare actual prior blit/state and cache. The added8byte1x1 and empty1x1 cases directly reject the old invalid legacy shapes. No expected pixel/tolerance was relaxed to get the fixture green.

S1 closes. The owner predicate is now established before the library await and checked immediately afterward, before the null-library notice. Both null and nonnull late results must be silent after a load change. The unit controls await actual library admission and work completion, then assert no fetch, derive, choice or notice. A distinct current-null positive retains the proper library-unavailable notice. This prevents the fix from merely silencing all failure feedback.

## N1

The new BuiltExports declaration names publishCpuColor's numeric parameter `viewport`, although the actual public export takes a `photometric` code and only1 selects RGB. All actual calls pass the right value, so this is a naming-only nit. Rename the parameter to photometric to avoid documenting the wrong boundary role. No substantive test rerun is needed for a parameter-name-only TypeScript declaration edit.

## Legacy fixture integrity

The existing8byte successful bulk commit now describes two mono pixels, matching its original allocation/ticket purpose. Zero-length address/ticket-reuse positives now declare a zero-pixel extent, for which the approved exact byte-shape relation permits zero. Nonzero1x1 empty rejection is separately pinned in the new tests. Thus this migration does not conceal acceptance of empty data for a real pixel.

Both memory-growth fixtures use `grownLen/4` mono columns and one row, matching their page-sized integral f32 payload. The inclusive64MiB commit uses4096x4096 mono pixels, exactly67108864bytes. Their old growth, copied-state/ring, cap and ticket expectations remain. These are agreeing metadata corrections, not a buffer-size cap relaxation or removed assertions. Shape admission itself does not change in this delta.

## Evidence and limits

Inspected `/private/tmp/F279-root-functional-79a06f/results.json`: all12 commands bind exact79a06f and record own0 with stable source hashes. The scope is76 unit controls,21 actual built-WASM boundary controls, scoped lint/types, served identity, full window/corners/colour suites and four named allowed guards. These root executions are not reviewer executions and are not a feature/sprint profile.

Inspected the native-source bridge and actual compiled mutation/restoration receipts. The dev artifact was built at a4aceb, with no native input changes in the later source bridge, and the final exact-tree boundary target executes that artifact with the updated tests. Original artifact SHA256 is `9d3100dfbdd523dfe19cc9ad21036747a746da8927fb6957345cd48d98757c8e`. The weakened-admission mutant atbc7a compiled successfully and its targeted both-route cases failed semantically. The unchanged original production in the separate worktree then passed the full21 target again. The first Option-remainder compile failure remains excluded as semantic proof. The final79a06f receipt independently reruns the full target, so the earlier intermediate source identities are not treated as sufficient alone.

The prior unexplained corners admission timeout remains a failed observation. Later stage-labelled and final runs pass without relaxing that timeout. Neither host noise nor a particular isolated cause has been proven by this review. The pure catalogue probe remains source-reviewed and unexecuted under the operator restriction. Dev WASM functional execution is not release-size, worker transport, real trap, memory or performance evidence. The four allowed guards do not imply a security profile or a full gate ran.

No native/Cargo/npm/browser/guard/security/probe, encoding, acquisition, memory or performance execution was performed by this reviewer. No tracked files, index or canonical records were edited. Broader F279 provider composition, whole-feature review and external acceptance remain separate obligations.
