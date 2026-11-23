# F-241 C4a existing-source public DICOMweb open review

Reviewer: Codex /root/review_f241_identity. Author: GLM. **3D / 0S / 1N**, repair required before component acceptance. This is a read-only source review, not an actual wasm/HTTP server/browser or whole-feature acceptance claim.

Frozen full tree `e9d54b07ddb99c1b6b51d225f0895dcb3d1d3828` over accepted private-wire tree `9a758ff84b47b97a039d7e65e7339bd2659c4f4e`, worktree `/private/tmp/ocelli-s48-f241-dicomweb-identity-glm`. Immutable delta is exactly six TS files,1002 insertions and7 deletions. The unstaged `.gitignore` change is outside this review and must not be integrated. Reviewed task, receipt, complete source/test delta and actual existing bounded client/common source response paths. Approved final DICOMweb design clauses and private plan d266 remain the authority. No source/index edits or runtime checks were performed.

## D1: fetch-to-post transition retains raw body, and preparation failures leak fetching ownership

`packages/core/src/video.ts:1255-1258` sets phase posted and removes the user abort listener, but never clears fetch.cell.bytes/kind or removes entry.fetch. Consequently a held native result keeps the complete captured HTTP raw body reachable from the POSTED pending entry, contrary to the task and the interface's own description at263-280. The independently allocated envelope is also posted, so the old body owner survives beyond its declared boundary. On accepted/refused response the map eventually removes the entry, but a delayed result can retain that body for the entire pending native operation.

At1246-1251, an encoder refusal deletes the map entry and rejects without fetch.dispose. This is reachable through a real RS response with an oversized boundary/context. The user's abort listener remains registered, and its later abort finds no entry and returns before removing itself. The missing-capture branch at1224-1237 similarly clears only the cell and deletes the entry without disposing the listener/controller. That fallback is not ordinarily reached by the real client's capture-first receive, but should follow the same owned refusal cleanup. Normal fetch failure/retirement already has the correct dispose pattern.

Required bounded repair: successful encoding must release captured raw refs and fetching state before POSTED, remove the listener and detach/delete entry.fetch while preserving the actual native outcome ownership. All unposted preparation failures must dispose the same fetch resources before removing/rejecting the entry. Keep abort-after-post unable to relabel native acceptance. Do not retain the raw body in posted metadata or add another tracker.

Missing controls: hold an actual client after receive or hold the posted native result, then verify the capture state is cleared/detached at transition rather than waiting for native settlement. Spy on a real user signal's add/remove to show encoder failure and the named missing-capture fallback remove their owned listener. Existing tests only check pending post outcome/abort signals, so they cannot detect these ownership failures. Source-level capture assertions can be paired with a narrowly instrumented existing client seam, without a production response-injection API or HWM claim.

## D2: common local open still leaves a pending entry after synchronous post failure

The canonical design explicitly says to refactor the common issue seam so existing local opens gain the same postthrow cleanup. `video.ts:602-615` still inserts a local open pending entry and calls #post unguarded inside its Promise executor. A synchronous postMessage throw rejects the returned Promise automatically with the raw thrown error, but does not delete the real pending entry or normalize it to local VideoError0. This path now also retires older fetching remote entries at601, so it is part of the new cross-input composition, not an unrelated new transport feature.

Minimal trace: remote A is fetching. Valid local B normalizes and retires A16, reserves its own id/intent and pending entry, then its worker post throws. B rejects by the arbitrary host error and its entry stays live. A later worker response under B's id is still eligible for the normal opened/adoption handler at1527-1602, because the supposedly failed request was never retired. No actual native response is asserted to occur after an ordinary failed browser post. The retained-entry state and wrong error class already violate the explicit cleanup contract.

Required repair: use a common bounded post/own-entry cleanup path for local and remote opens, deleting only the failed request's entry and settling VideoError0 with a static sentence. Retain the existing id/intent consumption and retirement rules, last accepted facts and unrelated posted requests. A later valid retry must work.

Missing control: the new postthrow test at3707 exercises dicomweb only. Add the local stream/instance failure path, assert own VideoError0/no error callback and retired pending identity, retain unrelated operations, then valid retry. A controlled late response for the failed id should be ignored and must not adopt metadata. This is a CPU request-lifecycle discriminator, not a claim of a naturally emitted native result after failed post.

## D3: new error paths can echo request-controlled text despite static-error contract

At `video.ts:2047-2049`, unknown-key normalization directly interpolates String(key). An unknown property whose synthetic name is a URL/UID/body string therefore copies that request text into the VideoError. At653-655, normalization catches arbitrary getter/proxy exceptions and forwards their Error.message unchanged. At1264-1267, remote postthrow similarly appends an arbitrary host Error.message. These are new local error surfaces and contradict the explicit task requirement for static new normalization/refusal sentences without UID/URL/body interpolation.

Concrete discriminators need no patient data: add an unknown property named a synthetic URL, use a request getter throwing Error containing a synthetic UID, and a controlled post throwing Error containing a synthetic body marker. Each currently appears verbatim in the returned local VideoError message. Normalize these new local faults to fixed safe class sentences. Preserve existing typed DicomwebError/OcelliError transport/encoder classes and native VideoError codes, rather than flattening their valid established policy. No playback onError should be synthesized for the unposted faults.

Missing controls: the malformed-request test accepts a broad union of error classes and does not inspect static text, while the new postthrow test explicitly expects the host message suffix. Add exact static-message/no-marker assertions and keep the intended existing classes for transport, encoder and posted native refusal separate.

## N1: receipt understates new test count

The immutable delta adds15 new video.test.ts test functions, not the receipt's13. Together with one index test this matches the reported full-core increase796 to812. Correct the receipt count and its scope wording. Tests remain CPU controls through the actual bounded client over injected fetch and a fake worker. Their eight-byte synthetic body is not established as a valid Part10/MIME instance and no native acceptance follows from its fixture name.

## Sound composition retained

The request primitive fields and fetch reference are captured before awaits. Client construction/endpoint validation precedes intent issue and retirement. Malformed/already-aborted input does not retire an older fetch. A normalized local or remote request reserves its id/intent before HTTP and retires only older fetching entries. The same reserved id/intent is posted, without fetch-then-public-open freshness inversion. Existing posted candidates remain eligible to adopt their own actual result while a newer HTTP request is merely pending/fails, and older accepted replies cannot unseat a newer actual acceptance.

The actual bounded DicomwebClient is reused with maxResponseBytes33554432. Receive captures only body/kind and returns, so native post occurs after retrieval rather than inside the client callback. Actual native15 remains VideoError15 instead of CommitRefused. User abort before post, close17 and worker death0 dispose fetching operations, after-post abort does not relabel native outcome. Existing transport errors remain named and unposted failures emit no playback callback. Late ignored-abort completions find no pending entry and do not obtain a fresh native intent. These are source/CPU composition conclusions, subject to D1-D3 cleanup and static-error repairs.

The new shared validDicomUid export preserves the existing predicate and is module-only, not a new public index helper. Options register the actual new request keys. Initial loader/options union, startup-ready ownership and canvas cleanup are intentionally not implemented in this C4a slice and are not counted as missing implementation defects here.

## Identities and evidence limits

SHA-256:

- video.ts: `dbd43dac8d327b9416e2769cfeb0d412290d11bfa0edd8ef343d8821201c0e49`
- video.test.ts: `efac6006179b0d1137e4e7c98bc2d4af56c25c7d532abd3692fef00d36787479`
- index.ts: `70c9b8604052218b51ca686b74313567d33dbe1da3d9c189e336fde5c96d67bf`
- index.test.ts: `af2e109876837c8e63a97932e1ba0dbaf16386ad57b8a7b2b3304ed80d161da4`
- options.ts: `84b3fe03544a9eddff3565a83359cc94614e518adeac1a9af1d46e17a1108f7b`
- dicomweb.ts: `0c1b25b441b4c355e5f805057294e1fdb4099e829c13cc5213a6d327e02844bf`

Own immutable git/Python read/hash/count commands exited0. Author reports focused230/full core812/typecheck/lint/four guards0. These are author executions, not mine, and do not resolve the missing discriminators. Root source checks are separate. No tests, builds, browser, GPU, native artifact, measurements, security profiles or subagents were run. Only this temporary report was written. Full provider merge/C1 preservation, C4b startup, actual module/HTTP/browser, budgets and deferred memory/performance/whole-feature acceptance remain open.

Coordinator disposition: repair D1-D3 before acceptance. The shared local issue seam is explicitly in scope under approved plan2923-2926. GLM receives the bounded repair while initial-loader C4b remains deferred. No product integration, ledger, commit or push.

Root independent actual-source probe: transpiled55 immutable e9d5 TS modules into scratch without altering logic. The actual VideoSource local open rejected a throwing post with raw error/code absent and the synthetic marker, then adopted a late mocked opened reply for that never-posted request. Both ordinary Error and VideoError thrown by the remote request getter also echoed the marker at code0. Node exit1 was the intended assertion failure, not import or setup failure. Receipt /private/tmp/S48-F241-root-open-independent-probe/results-e9d5.json. This proves the CPU pending cleanup and error policy defects under the mocked worker, not actual HTTP/native/browser behavior.
