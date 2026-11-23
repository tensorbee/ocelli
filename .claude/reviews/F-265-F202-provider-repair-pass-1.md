# F265 and F202 provider repair independent review

Disposition: 0 defects, 0 smells, 0 nitpicks. Prior D1 and D2 are closed in this bounded source repair. This does not accept the future waveform page, either full story, matched artifacts or canonical integration.

Reviewed immutable full tree `8ef1944684c32660c76eac8703bd4fabaf2fc56e` against composed provider `369ec246a92fa165d695bff0b34da2d703c316f8`. Exactly held.rs, serve.rs and waveform.rs differ. Compared the complete three-file delta and relevant owner definitions, caller paths and test controls with `/private/tmp/F265-F202-concrete-composition-independent-review-pass-1.md`. The intermediate bfd0 tree differs from final only by removal of the unused MetadataReader import from serve.rs. No page-waveform test or other untracked work is part of this review.

## D1, ordered retirement

serve.rs waveform_held now acquires ONE `(MetadataReader, InflightCharge)` source. On direct completion it explicitly drops the tuple. Cancellation before permit acquisition drops the same tuple, whose fields drop in order. The scheduled closure accesses source.0 but also explicitly drops source, forcing whole-tuple capture and preventing independent field capture/drop order. A discarded closure or unwind therefore retires the owned reader before its additional charge. Reply output ownership is unchanged.

waveform.rs prepare now similarly packages `(waveform, sample_charge)` before serializer invocation. Both serializer-error and output-charge-error question-mark returns drop the waveform vector before its logical sample guard. In the latter branch the record Vec, declared after the tuple, drops before the tuple as well. On success, source drops explicitly while the separately charged serialized output remains owned by WaveformRecord, whose byte field precedes its delivery guard. There is no extra copy or new Reply optional field.

The new output-charge-refusal control uses four f32 samples and counter MAX-16, so the sample charge can succeed and the independently owned nonempty WFM1 output charge must refuse. It checks the named error and original counter, followed by a successful retry. This is meaningful refusal-path accounting, not a measurement of intermediate destructor order. Source structure supplies the latter proof.

## D2, acquire while protected

held.rs charged_metadata_reader holds the cache mutex throughout lookup, posted capacity charge and Arc clone. The posted charge is acquired BEFORE cloning the escaping Posted Arc, so concurrent forget/eviction cannot remove the cache owner between those events. Checked-counter failure returns without creating an escaping Posted Arc. Prepared metadata uses SourceLease::new under the same lock and returns an empty additional guard, preserving its existing charge authority. Legacy metadata_reader and its existing callers are unchanged. The new method performs real ownership work, not forwarding only.

The posted control holds the returned source, forgets its cache association, verifies bytes and positive inflight ownership, verifies a second lookup is gone, then drops the source and checks weak ownership/count retirement. The overflow control checks no additional strong reference escapes and the saturated counter is unchanged before restoring and retrying. The adjacent prepared control checks the extra guard is empty and the single concrete SourceLease charge remains across forget and returns to zero. Together these discriminate lost ownership, double charging and failure leakage without claiming concurrent execution or a counter proves mutex ordering.

## Evidence and scope limits

Own work was immutable Git/source/hash inspection only. No tests, native/browser/build/GLM/runtime/security/performance acquisition, source/index changes or subagents. Root reports three charged-reader, three waveform-provider and two actual HTTP controls plus check passing, with final clippy rerun pending at assignment. Earlier unused-import clippy failures are historical failures, not green evidence. This source disposition does not assert that the pending rerun passed.

The accepted parent whole-tree union, worker_policy plus single Reply owner reconciliation, retained F202 routes and the fixed waveform serialization are untouched outside these three paths. Page generation/paint ownership and remote signal composition remain separate implementation work.

## Exact changed identities

- `examples/folder-viewer/src/held.rs` blob `d5b88f4c43ca2ab9b1fa6372c708dec50d302cf2`, SHA256 `2e5d35426dafe5911b2355078d5fbfb4c6f3efb5c8203e2525b49154a0a8cda8`.
- `examples/folder-viewer/src/serve.rs` blob `2ae3b7a99041cb6a7634bafa4e0544ee154b1faa`, SHA256 `760cc0787dca9bb359e143fa208a2756795954a426b9f5fb0f8904f7f8f4f9b1`.
- `examples/folder-viewer/src/waveform.rs` blob `9375593dfe1427b19cf7505efa40407e27854723`, SHA256 `71c1824835689da9ebcb2b593b02948c98aab54160d0a24dd42e2c83fe291403`.
