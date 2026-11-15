# F-241 library consumer checkpoint, independent pass 12

Reviewed 2026-11-15. Product author: GLM. Converted-RGB and source-identity plan amendments: root Codex coordinator. Reviewer: independent Codex agent review_f265, with no author-file edits.

Disposition: changes required. Counts: **4 defects, 1 smell, 0 nitpicks**. This remains a bounded raw-stream library checkpoint. Neither the checkpoint nor F-241 is approved complete. No browser or GPU grant was used in this pass.

## Exact reviewed identity

Worktree `/private/tmp/ocelli-s48-f241`, HEAD `091c85ad86d4faa1a208f84feda3651bb804b278`. Root supplied actual staged tree `4261271aafff4783469a8e7bcf87e6245301537f`, 24 changed paths. Independently compared every read-only index entry with that tree's recursive listing: all 2653 repository entries match exactly. Direct unstaged diff exits 0. Full staged binary patch against HEAD SHA-256 is `e3e56bc622f475588806785a3a63c430f8ed310e1361ac6c6edc9befe39764af`.

A direct `git write-tree` attempt failed because the sandbox denied index.lock creation. It supplies no tree receipt and changed no index. The supplied root tree was verified through read-only index/tree comparison instead. The canonical review index was not staged or changed.

| Source | SHA-256 |
| --- | --- |
| Worker approved plan | `91c7daa655f07d8cf23e168aacbb086b13af926574263adb13160c87d19f4d7a` |
| `packages/core/src/video.ts` | `c5bb3101d915a1a1771f0aba618cef2f9368cbf671cfe225bd0f5f01baef57d3` |
| `packages/core/src/video.worker.ts` | `0e99b8c9b0757a10ed4841b6dff022ac31338a8529e917b7d57e301b04f6dd22` |
| `packages/core/src/video-protocol.ts` | `57ed1f1758962cc5321df2dd9e7c8fd652f9819b37020edc9331da5dde7565f5` |
| `packages/core/src/video.test.ts` | `478ae8a4db1607ae6b59a576bc79d238c64fc7d521740fd7d89d35de9e03376e` |
| `packages/core/browser/video.mjs` | `fb14cae6ec1ea3c9e9ffbc07eccd4618e24d9da0e9d40283dc289ca8630df67c` |
| `video/video_glue.rs` | `dae3fd40a8d68dfaa3004831d3ac21b1a815429e18644fbe2812a71bf0f80669` |
| `crates/ocelli-wasm/src/video.rs` | `c0fb87707e02733a1da09c8154aa0e3269fb42df0471b5dd4c75d363c1b552fb` |
| `crates/ocelli-wasm/src/session.rs` | `14b626dbe868479b0ab7749ce101c713dee53f6603f89a0e4cd063345e461781` |
| `crates/ocelli-wasm/src/canvas.rs` | `f824c8cc0de326917e893dc2793f4f334d7a5522dab753bdc706443bb2dbee12` |
| `crates/ocelli-render/src/cpu.rs` | `4b004e2b9293bd4efaa7250caa44b794305671916d2a55ced5b700d75a8583fb` |
| Author browser receipt `/private/tmp/f241_proof_run.log` | `6eb4b65a5480811bbab749b0fac9d3c70bfcfc4f26c29d55a3e237983ca7c75f` |
| Own scratch CPU probe | `f033d5e3a17ff3ba7e32e919257e5c7515540b8ebd7f07e562bf5ce1d7277467` |

Read the full current union against HEAD, the pass 11 findings, worker progress through F241-proof-complete and current browser probes. Compared the union to pass 11's frozen tree as well. The fixture generator, fixtures, converted raster and most presentation code retain the earlier independently reviewed bytes. Since pass 11, session.rs changes only by removing the unnecessary clippy allowance. The current 40-line identity amendment is reviewed as part of this checkpoint, independently of its coordinator author.

## Own checks and evidence boundary

Node was pinned to 24.13.0. Actual commands and own exits:

| Check | Own exit | Observation |
| --- | --- | --- |
| `npm run build -w @ocelli/core` | 0 | Fresh current production library/worker dist |
| `npx vitest run packages/core/src/video.test.ts` | 0 | 40 tests |
| `bin/ocelli.sh test ocelli-wasm --features video-worker --lib -- --test-threads=1` | 0 | 110 native tests |
| `node /private/tmp/S48-F241-pass12-cpu-probe.mjs` | 0 | Structured adverse observations below through current production VideoSource dist and scripted worker |
| Complete read-only index/tree comparison | 0 | Exact supplied tree and index match |
| `git diff --exit-code` | 0 | No unstaged product differences |

The CPU probe exit 0 means the diagnostic completed and printed its observations. It is not a passing regression assertion. No security probe, browser, GPU, wasm rebuild, performance acquisition, full gate or whole-workspace test ran in this pass.

Author evidence remains separate: the retained functional browser suite exited **1**, with **16 of 18 rows passing**. Its source tree `6e41caebffa921d53475e10ee13cde09fac97bb8` differs from this reviewed tree only in packages/core/browser/video.mjs, verified by direct tree comparison. The two subsequent probe changes therefore were not executed by that receipt. Passing rejection and synchronous-throw rows in its permissive harness do not establish the production policy compatibility identified below.

## D1: synchronous-copy cleanup repair constructs JavaScript from a string

Where: video_glue.rs lines 86 to 98 and copy_promise around line 388. COPY_INVOCATION is constructed with `Function::new_with_args`, containing the copyTo try/catch source as a string. This is dynamic JavaScript Function construction.

The shipped embedding contract in docs/lld/typescript-packaging.md lines 390 to 407 specifies script-src self plus wasm-unsafe-eval on the worker response, without unsafe-eval. Its narrower wasm permission does not permit dynamic JavaScript Function construction. The standing CSP test's stated contract likewise refuses evaluating strings. The new thread-local helper is first constructed on the copy path and therefore cannot operate under that selected policy. This is an ordinary functional product compatibility finding from source, not a new browser policy experiment or claim of a newly measured failure.

Why the author browser row misses it: video.mjs's text helper at lines 648 to 650 sets only content-type, including for worker responses. That functional server supplies no CSP header. Its successful synchronous-throw row cannot establish the same route under the shipping policy.

Repair: catch invocation failure through a static supported boundary rather than constructing code from a string. Existing caught Function.call/Reflect machinery or an appropriately scoped static binding can provide that boundary without changing the policy. Preserve success, rejection and synchronous-throw cleanup, named settlement, closed-state observation and a following valid show. Add ordinary route compatibility evidence under the actual documented worker policy. Do not add unsafe-eval or weaken the policy to admit the new helper.

This is introduced by the pass 11 D10 repair. It does not retract the original inherited synchronous-throw defect or claim AC26 is accepted.

## D2: a failed resize republish cannot be retried through the public same-frame request

Where: video.worker.ts resize handler near lines 305 to 331, video.ts setFrame duplicate fast path near line 390, canvas.rs resize_cpu_canvas and publish_after.

A changed resize clears the bitmap, then the worker attempts publishCpuConvertedRgb. If the blit throws, it catches and discards the failure. There is no resize response to invalidate the shell's shown-index claim. The comment says the next show's publish is the retry, but requesting the same sample returns locally because shownIndex still matches and no show is pending. Repeating the same resize is unchanged and also does not republish.

Own public-shell probe: after show5, resize and setFrame5, show-request count remains 1 and shownIndex remains5. Requests are exactly open, show, resize. This CPU observation establishes the missing caller-to-worker retry. Combined with the inspected clear/catch path it establishes the broken recovery contract. No new actual canvas-alpha observation is claimed here.

Repair: represent pending/failed presentation separately from a decoded/shown sample and make an identical public request retry the publication. Retain the no-op only after an actually accepted presentation. Surface the refusal or otherwise provide an explicit public recovery path that does not require a different frame. Add the real VideoSource plus production-worker failed-blit/resize/same-index/retry control with RGBA and event counts. The current raw publish probe bypasses this shell path and cannot certify it.

This is a remaining pass 11 D7 composition defect despite the normal changed-resize browser rows passing.

## D3: successful replacement retains an invalid previous-source playback range

Where: video.ts successful opened response near lines 758 to 780 and play/setFrameRange.

Replacement clears shownIndex, lastRefused and lateFrames but leaves the old range. That range is frame-index-dependent state and can be invalid for the new sample table. Own production-shell probe: open60 samples, set range50 to59, replace with7 samples. Samples becomes7 but frameRange stays50 to59. Play stops without issuing any show. A valid new source is ready but cannot play under its inherited invalid range.

Repair: reset or explicitly revalidate the range as part of successful accepted-source replacement, consistent with the approved identity clarification's retirement of frame-index-dependent state. Keep the prior range on refused replacement if preserving the prior accepted source. Add a shorter replacement, longer replacement and refusal control, including a running or pending schedule. No new operator decision is needed to prevent an out-of-table inherited range.

This is an adjacent incomplete part of pass 11 D2, separate from its repaired metadata and shown-index epoch checks.

## D4: the corrected failed-blit probe still has two unqualified harness paths

Where: video.mjs D7_WORKER around lines 484 to 537 and page row around lines 1009 to 1048.

The worker awaits module import and initialization before installing onmessage. The page sends bind immediately after creating the module worker and does not wait for the new boot message. A message arriving while that asynchronous initialization is pending has no installed handler. The boot ping is also emitted only after those awaits, despite its comment claiming it is before anything else. Added trail logging can identify a timeout but does not establish correct bind delivery. The retained author timeout remains unexplained by execution until the startup handshake is made deterministic and rerun. I did not execute a new browser reproduction in this pass.

Even after delivery succeeds, the row asserts republishError matches injected blit failure. It plants `throw new Error(...)`, while canvas.rs js_error at lines 1181 to 1184 returns the literal canvas blit failed for a non-string JsValue. This is the same type of assertion mismatch explicitly qualified in pass 11. The new assertion has not been shown passing and is inconsistent with the inspected current conversion.

Repair the handshake or queue bind during initialization. Assert the actual named refusal contract and verify the planted branch separately, rather than require the thrown Error object's original message after the product maps it. Preserve before/after RGBA, failed publication and successful retry observations, and run the corrected selection. Also exercise the public retry path in D2 rather than only direct raw export calls. Passing ordinary resize rows does not prove either this harness or the failed-blit product path is sound.

The two problems are counted as one defective acceptance instrument for this single row. Neither is described as a completed diagnosis of the historical hang.

## S1: old-epoch successful responses still emit frame/ring callbacks

Where: video.ts shown-response handling near lines 787 to 812. The current-epoch predicate guards shownIndex and lastRefused, but successful old responses still resolve and emit events and onFrame callbacks unconditionally.

Own scripted protocol composition: hold an old show3, accept a replacement7-sample source, then answer the old show successfully. Current shownIndex correctly remains null, yet onFrame emits3 for the current VideoSource. This is an independently executed shell observation, not a demonstrated ordering from the repaired real Rust provider. That provider's new epoch and wait checks normally refuse old in-flight copies. Therefore this is recorded as an unresolved lifecycle discriminator, not a confirmed new real-provider decoder defect.

The identity contract says an old source cannot emit a late frame event. Either filter current-source callbacks together with current-source state, or prove the actual transport/provider ordering excludes every old-success outcome that reaches this handler. Include a held callback/publication across replacement control. Do not promote the scripted observation to a new canvas failure without that qualification.

## Disposition of the previous pass

| Pass 11 finding | Current bounded assessment |
| --- | --- |
| D1 latest return-to-visible intent | Shell pending-choice qualification and provider wait retirement are present. Own40/110 tests pass. Author D1 browser row failed its old sentence assertion, and corrected code16 assertion remains unrun. No clean browser acceptance inferred. |
| D2 source identity | Intent, accepted epoch, output/error callback filtering and landing checks are implemented. Current metadata/shown filtering has permanent CPU controls. Range reset remains D3 above, and stale callbacks remain S1. |
| D3 owned-worker failure cleanup | Handed-off flag now separates ready from source return. The permanent owned-worker refusal control passes in the40-test run. |
| D4 worker death | Terminal failure stops playback and rejects future open/show/resize without posting. Permanent tests pass. |
| D5 throwing listeners | Settlement occurs first and individual listeners are isolated. Permanent tests pass. |
| D6 running range | Range is reread each loop and after a wait. Permanent same-source schedule controls pass. Replacement's invalid old range is D3 above. |
| D7 resize | Changed resize now republishes and the author normal DPR1/DPR2 rows passed. Failed-blit public retry remains D2, and its raw acceptance instrument remains D4. |
| D8 shared cost comment | Correctly distinguishes export gating from shared compiled code and measured deltas. No zero-shared-cost claim remains. |
| D9 clone/transfer comment | Protocol and worker comments now describe structured clone with an empty transfer list. Caller-byte preservation test is present. |
| D10 synchronous throw | Invocation is caught through a Promise path in the permissive author harness. New dynamic construction violates the shipping policy, D1 above. No complete AC26 closure acceptance. |
| N1 unnecessary allowance | Removed from draw_cpu_converted. |

The finite converted-RGB seam still follows the approved source-shape and unclipped-value contract and retains native RGB guards. Its actual raster source is byte-identical to pass11. This pass does not repeat the earlier independent fixture regeneration, native CPU raster suite, full matrix or release wasm measurement. Earlier qualified observations remain attributed to pass11.

The source-identity clarification is sound in requiring distinct current open intent and accepted source identity, callback ownership and landing epoch checks. Its implementation needs the additional state and consumer controls above. It does not authorize new public options, numeric tolerances or budgets.

## Prior browser receipt and next concrete work

The author receipt passed open, 60-frame shuffled canvas identity, planted wrong identity, duplicate no-op, 60 exact decoded-plane comparisons, rejection close/next show, main-thread object boundary, synchronous-throw close/next show, normal accepted/refused replacement and ordinary resize rows. It failed D1's sentence match and the failed-blit row. Its header-free setup and current unrun probe edits are material limits. The progress assertion that the timeout is harness-only is not independently established. The suite remains failed.

Next owner is GLM. Repair the static caught invocation boundary, failed-resize public retry and accepted-source range state. Fix the raw probe handshake/assertion and add actual production consumer composition coverage. Resolve or qualify S1 through a provider-aware regression. Then rebuild and independently review the exact repair, with a fresh clean ordinary functional browser run under the documented policy when root grants the slot. No browser grant is necessary to report the current material source/CPU findings.

Whole-story work remains: the approved Part10 Rust ingest/attribute-policy bridge for instance-based loadVideo and DICOMweb bulk source, library window/invert/readout/region controls including the unclipped300 discriminator, folder worker-plane-to-local-process adapter and held converted frame/preview/value/measure consumers, PTS cine and named refusal UI, broader required container/depth/chroma/order controls, synthetic corpus and oracle dispositions, benchmark subject/runner/comparison and ffmpeg/browser-color/seek instruments. Those missing implementations are distinct from later host observations. Final actual release size/graph/export/public-API/provenance registration and complete AC acceptance remain owed. No quiet-host timing, corpus or oracle run occurred here.

Only this canonical report and independent scratch probe were written. Build outputs are ignored generated artifacts. No author source, plan, index, commit or publication changed. Browser/GPU stayed with root throughout. No restricted cybersecurity checks, patient data, corpus/data, F-273 plan or prohibited source was accessed.
