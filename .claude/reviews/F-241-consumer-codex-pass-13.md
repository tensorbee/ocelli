# F-241 library consumer checkpoint, independent pass 13

Reviewed 2026-11-15. Product author: GLM. Approved presentation amendment author: root Codex coordinator. Reviewer: independent Codex agent review_f265.

Disposition: changes required. Counts: **1 defect, 1 smell, 0 nitpicks**. The corrected standing functional suite passes, but an independently exercised real consumer combination exposes a new state/callback regression. This is a bounded raw-stream checkpoint, not F-241 completion.

## Exact source and artifact identity

Worktree `/private/tmp/ocelli-s48-f241`, HEAD `091c85ad86d4faa1a208f84feda3651bb804b278`, root-supplied actual 24-path staged tree `eef12396ab7aa67873f4ab04b269995d85f27bb5`. Independently matched all 2653 read-only index entries to that tree. Working files have no unstaged diff, own exit0. Full binary staged patch against HEAD SHA-256: `6d7f0e5a0961b79b3bcca6b1495c16520aa11c3e063e7991c93016db38ed5ae0`. Final index and working-state checks were unchanged after the runs.

The author's browser-run tree `c8b623179e66227be9c77650e2419cdd1939fc75` differs from this final tree only in packages/core/browser/video.mjs. Direct full-tree comparison confirms that claim. Its exact delta replaces the two transferred-canvas getContext readbacks with drawImage readers. No product fix is hidden in that delta.

| Source | SHA-256 |
| --- | --- |
| Approved worker plan | `489c99a089b42933b25ace09776893d897a79a2efc73aebb3700878d3622fd76` |
| `packages/core/src/video.ts` | `ab60b37fbc399894807895c470c9a51fe5fb6cfaca856039f76d28fa7a1986dd` |
| `packages/core/src/video.worker.ts` | `f80459d922aa342d2ea51ca3ac1806dafa7a25283d19028751a724648296311e` |
| `packages/core/src/video-protocol.ts` | `7226d91672dd21a28bbe29877dbd497136b75af712e71e2cdf86f64e66c8cd05` |
| `packages/core/src/video.test.ts` | `f38969143bb470bb0d50a9652c51f827502e0c95e50deef3373b338ad512462d` |
| `packages/core/browser/video.mjs` | `267e77992667853b1e9ee9c7e51b31db7fc39813e7abd4352f0cc0f711891b41` |
| `video/video_glue.rs` | `c9bc651a3786ef6329770852428fb174f52c5dda3fc2bad416cd9e8f7a75fcbf` |
| Fresh video wasm | `558d6a00cd936b23efc21d0a89c623e95b2bb2dfa6be371dece08e9aee1a3e21` |
| Own extended functional harness | `e025708c129b6958d36617017194d5881d9bc46205ac7f8357ad4d1758505ddb` |
| Own reduced combination harness | `e236e39276313c7625730e4c2dc1b33f71a86735e625f3a52a663c98f1b7f7fa` |
| Author17/18 browser log | `0a96ab92bee3698b84e228a423b93a9e3970b92dd15783703f205109ada978fa` |

Reviewed the complete union, pass12's4D1S, approved presentation amendment, latest author handover and new tests. Domain skills remained loaded before pixel/canvas work. No author source, plan or index changed.

## Own execution

Node24.13.0 and Chrome157.0.8103.52. Ordinary functional worker policy is the documented existing header, with no additional permission. No separate CSP/security suite ran.

| Check | Own exit | Observation |
| --- | --- | --- |
| `npm run build -w @ocelli/core` | 0 | Fresh current library and production-worker dist |
| `bin/ocelli.sh wasm-video` | 0 | Fresh release artifact2340981bytes, same hash as supplied author artifact |
| `npx vitest run packages/core/src/video.test.ts` | 0 |54 tests |
| `node packages/core/browser/video.mjs` | 0 after authorized sandbox retry |18/18 rows,60/60 canvas identities,60 exact decoded-plane comparisons, copy lifetime and failed-resize public recovery |
| `node /private/tmp/S48-F241-pass13-functional.mjs` | 1 | Standing rows pass, two additional held-copy/resize combinations fail, real replacement/cine and exact recovery-callback controls pass |
| `node /private/tmp/S48-F241-pass13-combinations.mjs` | 1 | Reduced real-provider repetition confirms unchanged-resize regression and separately qualifies changed-size anomaly. Four stale-ack/terminal combinations pass |
| Final index/tree and working diff | 0 | Exact supplied tree retained and no unstaged product change |

The first sandboxed Chrome launch aborted before tests, own exit1. The authorized external-sandbox retry ran the unchanged functional command and passed. That setup failure is not a product assertion. All browser runs close Chrome and their HTTP server in finally.

The suite's one-second cine row remains functional observation. Its logged presentation/late counts are not an AC13 quiet-host measurement. No timing benchmark, full gate, corpus, oracle or broader browser-family acceptance ran here. Author685-test and mutation receipts are historical evidence, not newly executed by this reviewer.

## D1: resize wrongly retires an in-flight frame choice while its real pixels still land

Where: video.ts resize near lines587 to591 and shown-response handling at lines861 to874. Every resize increments the same presentationIntent that qualifies a pending show. The shown handler resolves an older successful response but discards its current-source state and callbacks when that integer changed.

An unchanged resize does not select a different frame. The current source's outstanding frame5 remains the desired frame and the Rust provider legitimately completes and publishes it. Filtering its response as obsolete merely because a resize occurred leaves the public source and the actual canvas disagreeing.

Independent real-consumer sequence:

1. Load the generated H.264 clip through the actual VideoSource and built production worker, show0 and record callbacks.
2. Instrument the worker-local VideoFrame.copyTo to hold one actual completed copy Promise for frame5. This changes no decoder bytes or expected pixel values.
3. Issue setFrame5 and wait for the worker's positive held-copy observation.
4. Call an unchanged resize and wait for the actual private acknowledgement: epoch1, presentation3, ok true, changed false.
5. Release the real copy and await setFrame5. It resolves successfully.
6. Read the presented placeholder through drawImage and the independent fixture identity reader, with a bounded animation-frame wait.

Actual result in both own harnesses: canvas identity5, shownIndex0, callbacks exactly[0]. The reduced acknowledgement was `{type:"presented",epoch:1,presentation:3,ok:true,changed:false}`. No frame5 callback was emitted. The real worker and provider accepted and published the requested frame, so this is no longer only a scripted protocol ordering concern.

Repair: keep frame-choice identity distinct from resize/publication bookkeeping. Resize must not itself cancel a current-source frame selection. A successful completion that was not superseded by a different frame choice or accepted source must update the current shown/presentation state and callbacks even if resize occurred meanwhile. Continue rejecting obsolete-source completions and stale resize acknowledgements. Reconcile presentation acceptance with the actual worker effect without using a single issue-order integer to discard legitimate asynchronous frame completion.

Permanent discriminators must hold a real copy across unchanged and changed resize, observe actual pixels, shownIndex, named callbacks and ring publication, and preserve newer-frame-choice supersession. Add same-frame retry after refusal and accepted/refused replacement controls. Do not repair this by preventing the valid frame from landing merely to make its pixels agree with stale shell state.

This is introduced by the pass12 presentation-intent repair. The standing18-row suite does not include this interaction.

## S1: changed-size resize during the held copy has a separate presentation discrepancy

Relevant paths: video.worker.ts resize handler around lines309 to341, canvas.rs resize_cpu_canvas around847 and publish_after around929, and video.ts shown-result filtering at861 to874. The worker catches the resize publication refusal and posts the private result. The later show completion passes through the intent filter described in D1.

The same real-provider sequence with a genuinely changed extent produces a distinct observation. It was repeated using an initial canvas at the full fixture pattern size and resizing to75percent of that size, avoiding reliance on the first smaller setup.

The private result is `{ok:false,changed:true,error:"cpu raster canvas size was refused"}`. The source reports that named error. After releasing the copy, the pending setFrame5 still resolves successfully, shownIndex remains0 and callbacks remain[0]. The bounded fixture reader does not see frame5 and reads1 instead. The first extended probe also observed the named raster-size refusal and failed identity.

This is a retained actual execution observation, not a claim that read1 is the decoded sample index or that every changed extent is invalid. The identity reader scales the presented placeholder to the fixture grid. The required camera/geometry and retained-raster path for this in-flight resize needs independent qualification before attributing the pixel discrepancy to the same integer-filtering cause as D1. The ordinary settled-frame changed-resize controls pass.

Required continuation: inspect the changed-extent raster/selection transaction with a held copy, independently establish the expected presentation geometry and failure/retry behavior, and retain the original refusal and pixels as evidence. Do not change a tolerance or call this source discrepancy fixed by the unchanged-resize state repair without a real consumer replay. It is counted as one lifecycle smell rather than a second fully attributed raster defect.

## Previously reported repairs now established within scope

Pass12 D1: the string-built Function is removed. The bridge reads copyTo with Reflect and invokes it through the caught Function.call1 boundary. The ordinary policy-bearing suite passes successful copies, Promise rejection, synchronous invocation throw, closed-state observations and following valid show. This supplies functional evidence absent in pass12 without widening the policy.

Pass12 D2: failed changed-resize acknowledgement invalidates the accepted presentation. The identical public frame request is posted and restores opaque frame5 through actual VideoSource/production worker. The corrected standing row passes. The separate independent control checks the callback history is exactly[5,5], initial plus one recovery, rather than relying only on the standing row's includes5 assertion. Raw failed-blit instrumentation also passes its deterministic startup, positively observed planted branch, exact named canvas blit failed refusal and retry RGBA controls. These successes do not cover the new held-copy race D1.

Pass12 D3: successful replacement resets the range to null and refused replacement retains the accepted range. The54-test run includes permanent shorter/longer/running/refused replacement controls. Own actual-consumer challenge starts old cine with a real held copy, accepts replacement, starts new play and releases the old copy. The replacement range is null, current callbacks are exactly[0,1,2,3], shownIndex3 and playing false at the controlled range end. No old loop revives or adds an old-source callback in that tested sequence.

Pass12 S1: old-source response filtering is implemented, and the real held old-copy/replacement challenge above passes. This is stronger than the previous scripted-only observation for that particular consumer combination. Its current-source filtering now overreaches resize completion, D1.

Own real production-worker acknowledgement controls intercept only delivery of the actual private result, leaving its worker effect unchanged. Releasing an older resize result after a newer show retains shown5/callbacks[0,5]. After replacement plus new show it retains shown6/callbacks[0,6]. After close it revives no state/callback and the later show refuses code17. After an actual uncaught functional worker error it revives no state/callback and the later show refuses code0 with that error. In each case before/after claim and callback arrays are identical. These controls are independently run browser observations, not only private helper tests.

The earlier pass11 cleanup, terminal-worker refusal, listener isolation, running range, clone-comment and shared-cost fixes remain present. Converted-raster numerical source is unchanged from the previous review. This pass does not claim another independent regeneration of all four clips, all container/depth/chroma mutants, or a full module graph/size/export gate.

## Receipt qualification and ownership

The author's17/18 exit1 receipt ran before the drawImage correction. Direct source comparison confirms its last failure occurs in a transferred-canvas getContext reader. Own rerun of the corrected final source passes that row and all18 standing rows, so the narrow harness attribution is now established for that historical failure. This does not turn the additional failing combinations into harness errors or whole-feature acceptance.

GLM remains repair owner. Root may clarify the orthogonal frame-choice and resize/publication identities within the existing contract. Repair D1, qualify S1 and add discriminating permanent real-consumer controls before a fresh independent checkpoint review. No new operator decision, policy permission, budget or pixel tolerance is needed for this continuation.

The approved Part10 instance/DICOMweb bridge, library window/invert/readout/region controls, folder consumer and UI, required broader families/chroma/order evidence, benchmark runner/comparison/instruments, corpus/oracle records, final graph/size/export/provenance registration and complete AC acceptance remain outstanding. A passing bounded suite does not complete F-241 or its sprint.

## Resource release and mutation boundary

Browser/GPU were explicitly released immediately after the last reduced functional command, before report writing, in `/private/tmp/S48-F241-CODEX-P13-GPU-RELEASED`. All functional sessions completed and their finally blocks closed browser/server. No further browser/GPU command ran after that release. F-282 may acquire the slot.

Only ignored build artifacts, isolated scratch functional harnesses, the release marker and this unstaged canonical report were written. No author product, plan, index, commit or publication changed. No policy relaxation, nested agent, restricted cybersecurity check, patient data, corpus/data, F-273 plan or prohibited source was used.
