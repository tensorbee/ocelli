# F-241 C4b initial DICOMweb loader independent review

Reviewer: Codex /root/review_f241_identity. Author: GLM. **3D / 0S / 1N**, required initial-loader CPU oracles remain incomplete. No additional production source defect is demonstrated by this review. Bounded C4b acceptance remains open, without actual HTTP server/wasm/browser or whole-feature acceptance.

Reviewed immutable full tree `6cf40e0c8a7dc353917297cf2365766f752eb356` over accepted C4a `bad6dff786a6d0cb371879d25bd5fc11edbf74f5` in `/private/tmp/ocelli-s48-f241-dicomweb-identity-glm`. Exactly three paths change,950 insertions and110 deletions: video.ts, video.test.ts and options.ts. Read the task, author receipt, complete immutable source/test delta and relevant existing Source/bounded-client/worker fixture paths. Private approved startup plan d266 remains authority. Only this temporary report was written.

## D1: request mutation happens after the relevant work may already finish

This is a bounded CPU evidence finding, not an allegation that current source capture is incorrect. `packages/core/src/video.test.ts:4149-4165` scripts an immediate URI response and the auto-ready/auto-open FakeWorker, calls loadVideo, awaits settleFetch's two zero-delay turns, and only then mutates the request. FakeWorker replies ready and opened synchronously at202-228. The test therefore need not have any initial ready/HTTP/native operation pending when mutation occurs. A wrong implementation that rereads caller request fields after its ready or HTTP awaits can still consume the old values before this mutation and pass. Hold actual ready or the controlled response, mutate while it is provably pending, then release and require the old primitives/fetch/module choices at the real post. No guessed sleeps or extra source API is necessary.

## D2: the malformed-input test does not observe transfer

 At4168-4185, malformed/combined input cases use canvasStub, which does not count transferControlToOffscreen calls, and assert only no worker construction/no HTTP. A wrong implementation transferring the canvas before validation but still constructing no worker can pass while violating the claim. Use the existing countedCanvas helper for each relevant malformed membership/request/config refusal, assert transfers0 and factories0/fetch0. Add the bounded-client invalid endpoint/cache configuration branch explicitly. The current shipping order is correct by inspection, but the asserted no-transfer oracle is absent.

## D3: new startup/fetch cleanup combinations are not exercised

 The new16 initial-load tests omit startFailed, worker error and messageerror while ready is held, and ready-then-held-HTTP abort/terminal/late-body paths. These were explicitly in the C4b assignment. Existing C4a worker-death/HTTP cases exercise an already handed-out Source, not loadVideo's new gate and failed-load catch, property-handler disposal and ownsWorker cleanup. Add deterministic initial-load controls with exact primary refusal, once settlement, zero native open/late reopen, removed startup/source handlers and owned-versus-supplied termination. Include the initial posted native15 case to preserve the required VideoError mapping through this loader catch, rather than relying solely on existing-source native15 and the new initial Unsupported test. No browser, real server, native body decoding or new production policy is needed.

Required controls should keep injected controlled fetch and actual bounded-client behavior separate from scripted native worker outcomes. The existing eight-byte body is a transport fixture, not established valid Part10/MIME. Root's independent interim listener probes are useful evidence for their named cases, not a substitute for every missing initial combination or a claim of frozen runtime acceptance.

## N1: factory-abort wording describes no transient setup, source guarantees no retained setup

`video.ts:2822-2828` comments that a synchronous dispatch refusal leaves subscriptions unattached. But OPEN_DICOMWEB_STARTUP returns a rejected Promise when the signal was aborted inside the factory. loadVideo still adds the gate subscriptions, performs geometry and posts start before awaiting that rejection at2850. The catch then disposes the gate and source handlers. The factory-abort test and receipt say “no subscription/no post”, while the test actually observes zero retained listeners and no HTTP/native open. Its silentWorker does not record start/release posts, so it cannot prove zero worker messages.

The observable guarantee requested here is still coherent: no retrieval/native open, no retained startup subscriptions/source handlers and no termination of the supplied worker after failed load. Qualify source comment, test prose and receipt to that guarantee, or explicitly avoid transient attach/start if desired. Do not claim canvas rollback or reinterpret the correct no-native-open result as zero worker setup traffic. This is a wording nit, not an identified product failure.

## Source/lifetime reasoning that is sound

The three input union and key lists are consistent. Initial DICOMweb request fields/module URL/worker factory are captured before awaits, shape and actual bounded-client configuration validate before transfer, and already-aborted input refuses before canvas/worker/HTTP. Worker ownership derives once from the captured factory: any supplied factory is caller-owned even if options later mutate, and initially default remains owned. The actual offscreen transfer cannot roll back.

Immediately after constructing the Source, startup creates concrete gate/disposer data and reserves one fetching id/intent before geometry or ready await. Source state/presentation presence is not treated as readiness: a bare legacy ready resolves the actual gate. The same pending entry and id/intent feed the existing C4a fetched/failed pipeline. No fetch-then-public-open freshness inversion or second allocator is introduced.

Abort/terminal disposal removes the user listener, aborts its owned HTTP, clears captured refs and disposes startup subscriptions. The observed ready continuation checks own identity/phase/liveness/signal before HTTP, and body completion goes through the established exact-entry gate before posting. Losing pending gates can remain unresolved without retained worker listeners and without starting late fetches. The gate Promise's rejection continuation is observed on the inserted-entry path. Factory-abort, where no entry was inserted, is still reached by the loader-owned disposer in catch.

Failed-load catch observes the operation rejection before closing the internal Source, disposes the gate independently of pending-map ownership, clears only constructor-installed property handlers that still match their captured identities and then closes the Source. Caller-replaced property handlers survive. Only the immutable ownsWorker flag permits termination. The original geometry/start-post exception remains primary under normal worker cleanup. Raw/instance startup waits now expose their disposer outside the executor, so a throwing start post reaches cleanup too. The old accepted C4a encoder reachability/cleanup controls are not weakened by the test helper hoist.

Independent adjacent combination considered by source reasoning: ready and abort during the same worker event. Whether the gate listener first resolves ready or the abort listener first retires the pending entry, the ready continuation runs later and finds the entry removed/aborted, so no HTTP/native post starts. Similarly, a terminal error after actual ready but while HTTP remains pending rejects/disposes the operation, and a later ignored-abort body cannot allocate another id or reopen. These source conclusions are not runtime executions and motivate the missing explicit permanent controls above.

## Pins and evidence limits

SHA-256:

- video.ts: `99168a531722cf143b516224b70b00806c2e2e41687cf2152a7dbfd4e62aab53`
- video.test.ts: `b9f12ef911ff826876124f2fe5f81742ba630fc06a05c9f3cc0e42097a6a12d1`
- options.ts: `0b7f2f830ce79adca94f4b32d6ce14751500e3cd7b6eb104b34d5407c1bc14b2`

Own immutable git/Python read/hash/count commands exited0. Verified16 new test functions. The author records169 video/full833/typecheck/lint/scoped guards0. These are author executions, not mine. Root's interim cleanup probe had its own earlier source hashes, and its new frozen replay is separate evidence, not claimed here. The root stopped only the author's reporting process with130, not a source/test run, as instructed by the handoff.

No tests, runtime, browser, GPU, build/artifact, network, memory/performance/security checks, source/index/canonical edits or subagents were executed. Actual matched module/HTTP/browser, provider/C1 integration, artifact budgets, deferred combined-memory/performance and F-241 completion remain open.

## Coordinator disposition

All3 evidence defects and the wording nit require bounded GLM repair before
acceptance. Root independently ran the full833 core tests, types, lint and
four scoped guards, all7 own0 with stable source/index at this tree. Receipt:
`/private/tmp/S48-F241-root-dicomweb-initial-loader-6cf40e0c/results.json`.
Root also replayed3 independent frozen-source startup controls, prepare0 and
probe0, `/private/tmp/S48-F241-root-startup-independent-probe/results-6cf40e0c.json`.
Those passing executions do not supply the missing or nondiscriminating
permanent oracles. No source failure or whole-feature acceptance is inferred.
