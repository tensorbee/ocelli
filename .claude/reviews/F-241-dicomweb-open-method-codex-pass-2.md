# F-241 C4a cleanup repair independent review

Reviewer: Codex /root/review_f241_identity. Author: GLM. **1D / 0S / 1N**. The three prior production source findings close, but the encoder-failure regression is false green. No new production defect is established. Bounded C4a acceptance remains open pending the focused test repair.

Reviewed frozen full tree `6fcef45a91992ecda088b2b008029a67b1baa762` over flawed `e9d54b07ddb99c1b6b51d225f0895dcb3d1d3828`, with accepted private-wire base `9a758ff84b47b97a039d7e65e7339bd2659c4f4e`. Worktree `/private/tmp/ocelli-s48-f241-dicomweb-identity-glm`. Exactly two paths change,348 insertions and38 deletions: video.ts SHA-256 `2636bf34297ee394aa4d4fea65af20879bce54be5bde02adc0b760943eea2fbb` and video.test.ts SHA-256 `d2da5ef669ddabdf9b47ff27d70d5d462b162de98137686820f3432e2553a960`. Read the prior own review, repair receipt, full immutable source/test delta and old-source RED log. The unstaged diff is empty, including restored .gitignore. No source/index/build/browser or measurement mutation occurred.

## D1: encoder-failure test never reaches the encoder

`packages/core/src/video.test.ts:3928-3955` creates ControlledFetch and enables encoderFault, but never queues a successful fetch response before calling openDicomweb at3937. ControlledFetch's empty queue rejects TypeError("no scripted response"). The real bounded client maps it to DicomwebError Network. `DicomwebError extends OcelliError` at dicomweb.ts20, so the broad `rejects.toBeInstanceOf(OcelliError)` at3938 passes on that transport error. The transport-failure cleanup path removes the listener/aborts the owned controller, satisfying all remaining assertions. The encoder mock has not run.

This can stay green if the repaired encoder catch loses its fetch.dispose call entirely, because the test exercises #onDicomwebFetchFailed instead. The receipt's claim that this row proves encoder cleanup/class preservation is therefore unsupported despite the full817 passing.

Smallest repair: queue an actual successful URI response before issuing the first request, require the exact intended InvalidValue/sentence (and preferably a narrow reached-call counter/flag), then retain owned-controller true/caller-signal false, exact listener removal, zero native post/release/onError and valid retry. Preserve the mock's actual exports and finally reset. No production change, new public seam or unrelated test suite is needed.

## Prior production repairs close

Previous D1: video.ts1237-1283 now disposes on missing-capture and encoder refusal. After successful encoding it calls fetch.dispose, deletes entry.fetch and only then transitions to posted/posts the envelope. The cell clears raw body/kind, user listener removes, owned controller aborts after retrieval has settled, and posted pending metadata no longer retains HTTP ownership. Encoder OcelliError is preserved. Neither caller's signal nor native decoder is released by that cleanup. Source inspection closes the retention defect, missing dynamic encoder coverage is isolated in D1 above.

Previous D2: local OPEN_NORMALIZED at607-626 wraps its post, deletes only its own id on throw and rejects static VideoError0 without onError. Normal issue id/intent consumption and older-fetch retirement remain. The new test issues a real pending remote, retires it16 through valid local issue, observes static0 on failed local post, resolves the late remote without posting, delivers an own failed-id opened reply that must not adopt, then retries successfully. This is a meaningful fake-worker retirement discriminator, not a claim that native emits a reply after an ordinary failed browser post.

The raw old-source RED log shows the intended assertion failing because TypeError post refused is received instead of VideoError0. This is test-body semantic RED, not setup failure. Author records Vitest exit1 and repaired153/full817 green. The final immutable source has the guarded path. I did not execute the old-source run or independently observe an intermediate backup restore.

Previous D3: openDicomweb now has a simple outer static catch, rather than a generic readfield wrapper or trusting a caller-thrown VideoError. Unknown-key error text is static. Remote/local postthrow sentences no longer echo cause.message. New tests explicitly cover synthetic unknown-key URL, Error getter, VideoError getter and host body marker. Transport DicomwebError, encoder OcelliError and posted native15 remain separate, the outer catch does not flatten them. Existing native callback/error behavior is retained and unposted local failures emit no onError.

The missing-capture control correctly uses the existing client method spy to reach the named fallback. Its owned signal is distinct and aborted, while the caller's own signal remains false. The successful-post test observes exact listener removal while the native open is held, then caller abort remains inert. Prior raw/instance, metadata/range/presentation and posted actual-acceptance code is unchanged by this repair. No C4b startup behavior is implied.

Response helper adjustments create fresh owned ArrayBuffer-backed copies for Response construction in the test file. The source visibly uses `as ArrayBuffer` on those newly allocated buffers, rather than casting caller-owned views or changing shipping ownership. This is a test typing adjustment and not a new product concern. The repair receipt's precise “no casts of caller views” description is supported.

## N1: correction appendix misattributes local postthrow to original15

The original C4a receipt now correctly retracts13 in favor of15 video test functions plus1 index test, and the repair adds5 functions. However, its appended sentence “the15 include the local postthrow path” is incorrect. The original15 include remote postthrow and valid-local retirement of an older fetching request. The dedicated local postthrow regression is one of this repair's5. Correct that sentence without changing test counts or results.

## Evidence and acceptance boundary

Own immutable git reads, Python source/hash/count inspection and log reading exited0. No tests, builds, browser, GPU, artifacts, measurements, security profiles, canonical/source/index edits or subagents were run. Author reports153 video/full817/typecheck/lint/scoped guards0. These are author executions, not independent reviewer runs. Root's separate actual Source replay is not claimed as mine.

No new native/worker/protocol/HTTP-client/dependency/plan/budget surface changes. Provider/C1 merge, initial loadVideo DICOMweb startup and abort ownership, actual wasm/HTTP/browser acceptance, artifact budgets, combined memory/performance and whole-feature completion remain later obligations.

Coordinator disposition: source repairs close, but do not accept C4a until the encoder-path control is repaired and reviewed. Root pre-check stopped before tests because an untracked progress note was present, then preserved that note under ignored scratch. No passing root6fcef receipt is claimed. GLM receives the bounded test-oracle repair.
