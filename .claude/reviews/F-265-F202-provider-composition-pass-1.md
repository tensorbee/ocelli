# F-265 and F-202 concrete composition independent review

Result: 2 defects, 0 smells, 0 nitpicks. Whole-tree composition preserves the parent contributions, but inherited waveform accounting needs repair before source acceptance.

Reviewed frozen union `369ec246a92fa165d695bff0b34da2d703c316f8` with explicit base `e07b664052e5fb960880b30bb2861d7b34d966ed`, ours `c133422d4c28c4fbeba4aeaa08a8e0813c482598` and theirs `c1ac768ac1f4c2ec3946fb2a670aa831de561009`. Read the receipt and prior composition audit, then independently classified every Git mode/blob entry from the four immutable trees. No live product or index was read as the authority.

## Whole-tree and conflict preservation

Independent classification exactly matches the receipt: 2942 identical entries, nine F-265-only entries, eleven F-202-only entries and three divergent two-sided entries. Every identical or one-sided result matches the required parent, with no unexpected entry. This includes both complete providers, tests, worker/browser files, dependency manifests and shared existing video source. There is no file-allowlist substitution or dependency resolution change.

The three divergent results are:

- ocelli-dicom/src/lib.rs: `dc028d8e86e2d83acef6d6639b177af0a9797091`, exactly ours.
- Folder preview.rs: `0c62f754346c7fd1c4fe87f3071496473aa8c49f`, exactly ours.
- Folder serve.rs: merged `1165bd98b8f6444ae6c4f4117f3bbebc1d55aa9f`.

Exact-ours lib/preview is justified by their actual contents, not by picking a parent: ours already contains the complete F-202 frame_presentation module/re-exports and shared-resolver preview conversion. Comparing the result against theirs adds only the F-265 waveform module/exports, inspect hint and its metadata-class controls. F-202 consumers and resolver behavior survive unchanged.

Serve preserves the fixed worker routes and bytes, four normal render/decode asset routes, missing-build error distinctions and existing controls. It also preserves waveform POST dispatch, body/held preparation, library leaf and controls. Reply has one boxed owner plus worker_policy. Both literal Reply constructors initialize worker_policy false and owner None. Only worker_script_reply enables the worker policy. Writing uses the same Stream owner for body bytes and video source headers, the same UnsupportedMatrix value for its numeric header, and the Body guard for collected video/waveform outputs. Reply's body field drops before its owner guard, so its normal delivery/drop order is correct. No rejected second optional charge field has returned. This is source inspection of the response-policy consumer, not execution of a security suite.

## D1. Separate charge locals can retire before the owned allocation

Inherited waveform_held at serve.rs:1064-1099 declares reader before source_charge. The acquire_decode cancellation return at :1088-1089 drops locals in reverse declaration order, releasing source_charge while MetadataReader::Posted still owns its Arc. If the file was evicted while waiting, that Arc may be the final allocation owner. The explicit success-path drops do not cover this cancellation path. The same ownership should remain ordered if a scheduled closure is discarded before execution or unwinds.

The coordinator's proposed `(reader, source_charge)` tuple is sound: tuple fields drop in index order, and an explicit drop(source) after using source.0 forces capture of the whole tuple in the closure rather than independent field capture. It adds no forwarding wrapper, allocation, Reply field or protocol. Direct, cancelled-before-permit, undispatched and executed paths must all own the same tuple.

An adjacent inherited instance of this same defect exists in examples/folder-viewer/src/waveform.rs:25-36. sample_charge is declared after waveform. If write_waveform_record at :34 returns its documented allocation/framing error, the question-mark exit drops sample_charge before the still-owned calibrated waveform vector. Package waveform and its sample charge in ordered ownership too, retaining the explicit bytes-before-charge ordering of WaveformRecord. This is the same retirement invariant, not a merge-loss finding.

The drop-order invariant can be established by independent source inspection of the concrete ordered tuple and whole-tuple closure capture. Retain the actual producer/refusal/scheduled-route controls and verify final counters. Deterministically cancelling acquisition or dropping an undispatched owned closure is useful where the existing scheduler seam permits it. Do not claim a final zero counter measured the intermediate drop order. New destructor-observer machinery, timing/RSS acquisition or real allocator exhaustion is not required for this repair.

## D2. Posted metadata is cloned before its borrow charge exists

MetadataReader acquisition at held.rs:2146 clones PostedBytes under the cache mutex, then unlocks. waveform_held creates source_charge only afterward at serve.rs:1072-1076. Concurrent eviction/forget between those actions can remove the charged LRU owner while the returned Arc remains live and has no borrow charge. Correct eventual drop order does not close this distinct acquisition race. Prepared metadata already avoids it through SourceLease::new under the same mutex.

The coordinator's proposed separate charged_metadata_reader API is a concrete fix without changing legacy callers: under the cache lock acquire the Posted charge before cloning its Arc, then return `(MetadataReader, InflightCharge)` in that ordered ownership. For prepared metadata, return its existing charged SourceLease plus an empty additional guard. Failure to charge returns without creating another Arc. The waveform route consumes this ordered tuple and adds no later uncharged acquisition interval.

A deterministic returned-borrow control can acquire the charged result, forget its file, and verify its bytes and positive charge remain live until ordered retirement, then return to baseline. A checked-counter-overflow refusal must create no escaping borrow or changed cache association. Source inspection must separately establish that charging and cloning occur under one cache lock, since a final counter test alone cannot prove absence of an intermediate unlock gap. Prepared-source borrowing needs an adjacent control to ensure no unnecessary second positive charge or lost SourceLease. No timing sampling, stress loop or new observer machinery is required.

## Scope and disposition

The frozen merge itself preserves every parent contribution. The two defects are inherited provider accounting gaps exposed by the requested RAII review, not claims that the textual merge deleted code. The response-owner rename and worker-policy combination are otherwise clean. Root's reported scoped checks do not replace source review and were not rerun here.

Waveform page ownership and painters are intentionally still to be implemented. They must retain distinct signalDisplayed and remoteDisplayed semantics and remoteLocalAction isolation. This composition does not establish F-265/F-202/F-241 feature acceptance, matched artifacts, deferred measurements or canonical integration. Read-only inspection only, with no product/worktree/index mutation, native/browser/test execution, GLM or nested agents.
