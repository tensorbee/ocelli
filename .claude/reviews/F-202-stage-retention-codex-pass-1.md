# F-202 stage retention independent review, pass1

Verdict: 1 remaining defect, 0 smells, 0 nitpicks at frozen `bdbfca2e84bc61d3d5958c0cc45957e60201dc28`. The remaining defect is the known D3 native OW per-step allocation, which this partial repair has not removed. Borrowed UID comparison, retained presentation and encapsulated frame storage are otherwise source-clean. This is not whole-feature approval.

## Exact input and independence

Reviewed the complete remote.rs-only delta against `ee696a730bae060a9dff1bda1800ec1711506cd4`, plus actual MultiframeMetadata validation, encapsulated index construction, strict source parser and native word-provider interfaces. All reads used immutable Git objects. The authored additional remote_native_endian.rs fixture is absent from this snapshot and explicitly excluded from self-approval. Its author handoff is separate. A later root lifecycle test and later production repair are not silently included without their frozen identities.

## D1: Native OW still materializes a Vec on every decode

The native branch still invokes `value.to_multi_int::<u16>()` for each frame step, then reconstructs every word into native_words. The actual installed dicom-core provider signature returns Result<Vec<T>,ConvertValueError>, not a borrowed word slice. Thus a pre-sized output vector does not make the route allocation-free. The newly removed repeated presentation/index allocations are real improvements, but the remaining native allocation is route-owned conversion work and cannot be reclassified as codec-internal working storage.

The nearby comment claiming no per-frame allocation remains false for this path. Move the word conversion and serialization into staging while retaining the former decode-time refusal as a stored Result. At decode time borrow the retained byte buffer. Keep original transfer order for reconstruction and native indexing and canonical LE for unpack. Preserve exact per-frame encoded identity selection. No additional allocation counter/performance acceptance is asserted by source inspection.

## Verified retained presentation contract

ExpectedInstanceIdentity::try_new validates and stores unchanged strings, so exact borrowed comparison with the retained validated triple preserves acceptance and WrongUid/frame refusal ordering without allocating three requested UID Strings per step. No normalizing behavior was lost.

PresentationCache sizes its per-frame vector from the actual parsed sequence item count, not unbacked Number of Frames. MultiframeMetadata::new already requires that a present sequence count exactly matches the positive declared frame count. When that sequence is absent, frame resolution has no per-frame dependence and one common record is correct for every admitted index. A present malformed sequence/count is refused before this cache builds. Actual sparse frame items containing only fallback attributes still receive their own cached result. try_reserve_exact fails TooLarge instead of inventing a numeric frame cap.

Cached sequence, window, function and rescale results preserve the previous decode boundaries. Sequence refusal is applied before image decoding. Window parsing/pair mismatch is applied after decode/unpack but before writing output samples. Rescale is applied in the mono arm only. Unknown function is retained inside the selected window and applied at the former final window-record boundary, rather than causing an early staging refusal or being defaulted. The colour arm still ignores the cached rescale result, preserving its distinct pipeline. No arithmetic or error-vocabulary change was found.

The common entry resolves frame0 redundantly when a per-frame vector exists but does not introduce an additional decode-time lookup or different refusal. The declared index is checked before per-frame access. A request cannot use missing cached records past the validated frame count.

## Encapsulated frame ownership and bounds

The encapsulated provider index is built once against the staged immutable parsed object. Its selected fragment bytes are copied into an owned flat vector and one checked span per proven frame. No borrowed index escapes staging. Per-step decode borrows the selected span and hashes the exact requested encoded frame, preserving the prior concatenation and identity semantics, including provider-selected pad exclusion.

Before reserving by frame count, the existing index proves its count against actual fragments or populated offset/length evidence. Empty BOT with more declared frames than fragments refuses, populated counts must match, offsets must form actual fragment boundaries and extended evidence requires one fragment per frame. Ranges therefore are not allocated solely from an unbacked declared count. The byte reservation comes from actual bounded fragment lengths. selected disjoint frame spans do not exceed that total. Slice access remains checked.

Stored index errors are applied at the former decode boundary after sequence refusals, not treated as successful frames. This avoids moving those decode errors to stage merely because their index is prepared once.

Investigated and rejected a potential false positive: removal of prepare_instance's encapsulated_total call appears to move NotEncapsulated from stage to decode, but current strict Part10 preflight rejects native Pixel Data under an encapsulated transfer syntax before prepare_instance. It also requires valid pixel-sequence framing. On supported32/64-bit targets, the actual64MiB body bound prevents fragment-length summation overflow. No reachable error-order regression was established, so no second defect or redundant guard is requested.

## Evidence and limits

Inspected stage-retention receipts. Native15 tests and native scoped clippy own0 were recorded at intermediatefddf85a5f4252f3078f849ca1c9e919b85cca14d, not automatically attributed to every later tree. Exactbdb records wasm32 scoped clippy and release decode build own0. Its actual generated-module caller reports own0 with SHA256 `3ee0643e09165f6332db7275d1a66824a1f4a8d458b91deb44475b11a4731e8b`, all76 fact bytes including independent content/series literals, five out-of-order steps, ticket lifetime and functional memory growth. These are coordinator-executed observations, not reviewer runs or performance measurements.

The newly root-authored bad-window lifecycle fixture initially had a setup collision matching UID digits. Its corrected unique complete DS-element form and expanded receipts need their own frozen source review. Neither setup failure nor a future successful test is included as bdb source evidence here. Reviewer-authored BE32/odd8 tests require the root's separate independent review and execution and are not self-approved by this report.

Auto-window and actual codec-internal working allocation remain outside a narrow route-owned staging claim. Native word Vec conversion is not outside that claim and is the concrete remaining D3 defect above. No measurement, size-budget rebaseline, whole-feature or integration approval follows.

No Cargo, rustc build, browser, guard, security/CSP check, probe, encoding, timing, memory or performance acquisition was executed by this reviewer. Own work was immutable source and receipt inspection. No tracked source, index or canonical record was edited during this review.
