# F-241 library consumer checkpoint, independent pass 14

Reviewed 2026-11-15. Product author: GLM. Frame/geometry clarification author: root Codex coordinator. Reviewer: independent Codex agent review_f265.

Disposition: changes required. Counts: **2 defects, 0 smells, 1 nitpick**. Pass13's unchanged-resize frame-ownership defect is repaired. A different late-result ordering still invalidates an already accepted presentation. The prior changed-size pixel observation is qualified as crop plus compositor delivery for the tested source and view, rather than a newly established renderer defect.

## Exact reviewed identity

Worktree `/private/tmp/ocelli-s48-f241`, HEAD `091c85ad86d4faa1a208f84feda3651bb804b278`, full24-path staged tree `1819bb9a54ff5d100447806259f1406a7b5566a0`. Root supplied its actual write-tree receipt. Independently matched all2653 index entries to that tree. Direct unstaged diff exits0. Final checks retain the same identity.

Full staged binary patch SHA-256 against HEAD: `cf387b42cdfa166c5e8f7ea6e25548c6f167fffd5ed5b713ae18cbdea71ae072`.

The author-run index tree `137320ef89944013c649c5b44bb7f27ff8974ad7` differs from the final tree only in packages/core/browser/video.mjs. Inspected the complete delta: it reinstalls the held-copy proxy after importing the production handler. Thus the restore run used that earlier staged tree plus an unstaged harness correction. It is not claimed as an exact137320ef run, nor assumed to be an exact final-tree receipt without this qualification. Product core/wasm sources match.

| Source | SHA-256 |
| --- | --- |
| Approved worker plan | `2f27521aa6039eba71719c39b88265ff434a856508fcd2ee6191fdc51e949030` |
| `packages/core/src/video.ts` | `d3c8edcfc35ebe9556f9d53f246c2ab42afa543ebaf6f2d385b59c2bbd760988` |
| `packages/core/src/video.worker.ts` | `e469bec4a058522bbf0de704c76f4b9e8594e9406f6b4f0dcdf68838ecb1b0c1` |
| `packages/core/src/video-protocol.ts` | `bdb703b14760bb46f83cebf3e8904dcf40475d7f4841c2368f053c8b253aa629` |
| `packages/core/src/video.test.ts` | `cc0adc872e282fc70c2641368776a9d0b7d4b70478a99fa526b592029aa5adc0` |
| `packages/core/browser/video.mjs` | `9c00e58ff1464bfc2dcf40a4a3888b7d5a2d2338bb9c8dc998b741e85e86a77d` |
| Unchanged `video/video_glue.rs` | `c9bc651a3786ef6329770852428fb174f52c5dda3fc2bad416cd9e8f7a75fcbf` |
| Video wasm,2340981bytes | `558d6a00cd936b23efc21d0a89c623e95b2bb2dfa6be371dece08e9aee1a3e21` |
| Own final geometry harness | `23f511367e252c9c9a1d534513d8a637cad9a737166b98c718eb8b00eb483e58` |
| Own final geometry log | `bb703e5890d0cf2e666aad204718b3ffddd3861b47e1b197fc5dfaf9430ddae4` |
| Own standing log | `85f300cf0f99047ef697b18d405e5543b7b6aa448c4db537781cbd746875ea64` |
| Author restore log | `87289e6941060a22e623147017b1ccbbd8383f310c95a2f9fe55ad456287c531` |
| Author mutation log | `bb9c3c8954ae6f8f7168c707cda9a2f73cdcb68597735da23a9bdfc058591697` |

Read the full union and delta, approved clarification, pass13 report, author progress and repair log. Domain skills remained loaded for pixel/geometry work. No author implementation was changed by the reviewer.

## Own execution and limits

Pinned Node24.13.0, actual Chrome157.0.8103.52. Own commands and actual process exits:

| Check | Own exit | Result |
| --- | --- | --- |
| `npm run build -w @ocelli/core` | 0 | Fresh final library and production-worker dist |
| `npx vitest run packages/core/src/video.test.ts` | 0 |58 tests |
| `node packages/core/browser/video.mjs` | 0 |20 logged checks, all pass. Includes held unchanged-resize state/callback repair and retained qualified changed-size observation |
| `node /private/tmp/S48-F241-pass14-geometry.mjs`, initial diagnostic | 1 | Exact crop/compositor observations and real late failed-ack regression |
| Same isolated geometry command, qualified diagnostic | 1 | Repeats regression and matches held-copy canvas hash to the qualified crop |
| Read-only final index/tree comparison and unstaged diff | 0 | Exact supplied tree retained |

Ordinary Chrome commands used the authorized external-sandbox route because previous passes established the sandbox launch limitation. No separate CSP/security suite, policy relaxation, quiet-host acquisition or timing benchmark ran. The standing one-second cine counter is functional evidence only.

The wasm artifact was identified rather than rebuilt here. Its bytes match this reviewer's fresh pass13 release build, and the repair changes no Rust source, wasm manifest or provider graph. The current core dist was rebuilt before the actual final functional suite. This is not a final integrated graph/export/size gate.

The author689-test and native/clippy/gate/mutation receipts are historical author evidence. Own pass14 does not relabel them as independent executions. The wrong-shared-counter mutation log contains the expected two held-copy failures. Earlier missing-proxy setup failures are not valid regression evidence. The final proxy correction is inspected and independently exercised by the current standing suite.

## D1: a delayed failed resize result invalidates a later accepted frame publication

Where: video.ts #onPresented, particularly its failure check `lastFrameIssue <= response.geometry`. Frame issue order and actual accepted publication order differ when a real frame copy is pending. Source/geometry equality alone does not establish that a resize failure still describes the currently accepted presentation.

Own real VideoSource/production-worker sequence:

1. Open the generated64by64 H.264 source and show0.
2. Hold the actual frame5 copy Promise in the worker. The normal provider still owns decode/commit/publication.
3. Request48by48 resize. Its real publication refuses because the newly selected frame is still unavailable. A controlled worker-local postMessage wrapper intercepts the actual presented result before the native send, retains it in that worker and reports a separate held-result marker. The production resize handler itself is unchanged.
4. Release frame5's copy. Its own show successfully publishes. Before the delayed acknowledgement: shown5, callbacks[0,5], no error delivered, show-post count2. Actual48by48 canvas hash matches the qualified frame5 crop below.
5. A test-only release message tells that wrapper to forward the retained result through the original native postMessage, after the actual show publication and successful show response.
6. Request the already accepted frame5 again.

This ordering is deliberately imposed before native message posting. The current production worker posts immediate results over one FIFO worker channel. This review does not establish spontaneous transport reordering or claim the uninstrumented handler naturally sends this ordering. It tests the already approved delayed-result invariant through the actual production handler and shell, with a controlled postMessage wrapper. Native FIFO ordering of the messages actually sent is preserved.

Observed in both own diagnostics: the old result emits its resize error and clears the accepted presentation claim. The otherwise identical public request now posts another show, count2to3, and emits an extra frame callback, changing[0,5]to[0,5,5]. The actual accepted frame was already valid before the old result arrived.

This is a state regression independent of whether an earlier resize error should still be delivered to its owner. The defect is invalidating the newer accepted presentation and making an identical request cease being the documented no-op. The current comparison uses frame issue2 versus resize issue3, although frame2's publication actually completed after resize3's failed publication.

Repair: qualify geometry results against actual accepted presentation effects, not only request issue order. A provider-side publication identity or causal snapshot, or an equivalent mechanism, must distinguish these effects without assuming request issue order equals accepted publication order. Preserve the pending current-source frame choice and its own outcome. A previous failed publication must not invalidate a frame that successfully published after it. Conversely, a genuinely later geometry failure must still invalidate the bitmap it cleared and permit retry. Do not fix this by dropping every failure merely because some show was issued or by treating the earlier resize refusal as the later show's refusal.

Add a permanent real held-copy plus held-ack control with the exact ordering above, a successful accepted canvas before old-result delivery, unchanged state after delivery and zero extra show/callback for an identical request. Keep the inverse ordering, valid failed-resize retry, newer-frame supersession, replacement and terminal-state controls.

## D2:48-pixel resize checks assume a refit and can pass on a stale compositor image

Where: video.mjs D7 changed-DPR1 and refused-resize rows, and their full-frame identity wait. The reader stretches the entire presented placeholder to the64by64 fixture grid and expects the complete frame5 identity after resizing the raster to48by48.

The actual operation does not refit the camera. `VideoSource.resize` posts an extent change. The worker calls resizeCpuCanvas and republishes. Session.resize_cpu resizes raster storage and syncs its buffer. The default View remains unfitted identity at unit spacing, as View::new/anchor document, and index_map uses that unchanged view. At DPR1, source coordinates0to48 remain visible. A64by64 source is cropped to its top-left48by48, not scaled in full to48by48.

Own qualified source and extent: metadata coded/visible64by64,60 samples, avc1.64000A MP4. Baseline frame5 at64by64 is observed before resizing. For48by48, the hand-derived unchanged identity map predicts source(x,y) at target(x,y), so the expected visible byte rectangle is exactly the preceding frame5's top-left48by48. This is a relative geometry discriminator using a previously independently identified frame, not a new general pixel oracle.

Own actual observations after a successful resize acknowledgement:

| Observation | Page placeholder | RGBA evidence |
| --- | --- | --- |
| Immediate read after acknowledgement | Still64by64 | Old full-frame hash `f542764e4c69fdaeffb93452abe31de44a9ff81f9d00ac70656774c261bda16c` |
| After the next rendering step |48by48 | Exactly0 differing bytes from the predicted top-left crop |
| Later stable read |48by48 | Same exact crop and same hash |
| Actual worker's bound canvas |48by48 | Hash exactly matches the page's stable48by48 bytes |
| Refused DPR0 resize |48by48 retained | Same hash, changed false and named DPR refusal |

The stable48by48 RGBA SHA-256 is `48bbd1ba2cd5adc1b70a9b1f27c214a820ea84c05a0b819268a115a0e40bed31`. The visible point(40,24) is[85,85,85,255], in frame5's surviving lower block. Own held-copy/changed-size case before the delayed acknowledgement has the identical48by48 hash, shownIndex5 and callbacks[0,5]. Thus the tested changed-size read1 is consistent with a cropped frame5 being fed to a full-frame code reader. It is not evidence that frame1 decoded or a new renderer pixel defect.

This also explains a concrete false-positive route: public resize is asynchronous and the test does not await the actual geometry result and matching presented extent. The old64by64 compositor image still reads5, so the identity wait can pass before the new48by48 crop arrives. Waiting longer can instead expose read1. A single GREEN run cannot qualify this acceptance assertion.

Repair the instrument around the actual selected camera contract and actual accepted/presented extent. Use a geometry-qualified comparison or a separately explicit fit operation only if that operation is part of the tested contract. Do not replace expected5 with expected1, extend a deadline, weaken a threshold or silently introduce product auto-fit. A cropped identity fixture may omit distinguishing code blocks, so it cannot necessarily prove every frame index through its original full-grid reader. Preserve full-frame identity coverage at an appropriate extent and add discriminating geometry/refusal controls for the crop.

The initial diagnostic computed an early crop-difference number using48stride while its immediate placeholder was still64wide. That shape-mismatched number is not used as evidence. The qualified rerun records it as null until dimensions match. Original script/log are retained. No product test threshold or expected value changed.

## Qualification of the previous findings

Pass13 D1, unchanged-resize frame ownership, is repaired: the current standing real-provider row now returns canvas5, shown5 and callbacks exactly0then5. The permanent control discriminates the author's wrong shared-counter mutation. Its frame/geometry separation also preserves each show's actual response outcome.

Pass13 S1 is qualified for these retained scenarios. The named resize error is distinct from the later successful show. Source inspection explains why a valid extent can encounter RasterError::Canvas: selection change clears the current selected source in Session.apply_commands, and draw_committed_target returns Canvas when last_meta is absent. The error sentence alone does not prove device_extent rejected48. After the held frame commits, the actual cropped bytes match the settled crop. No size guard or renderer repair is justified from the prior error/read1 alone.

The prior ordinary failed-blit retry, synchronous throw/rejection cleanup under the documented policy, source replacement range reset and callback/terminal-state controls remain present. The standing current suite passes those selected rows. Pass13's independent old-cine replacement and stale-ack controls remain prior evidence. D1 adds the missing ordering where the frame was issued first but its actual publication was accepted after the failed resize effect. It is not covered by the older test where the new show was issued after resize.

## N1: author browser row totals are overstated

The author handover says22of22 restored and20of22 before fixes. The retained restore log contains20 ok lines, and the mutation log18 ok plus2 FAIL lines. Own current standing log also contains20 ok lines. Correct the delivery record to those actual check counts unless separate omitted checks are identified and evidenced. The60-frame identity/plane loops are separate per-row observation counts, not extra check rows.

## Continuation and release

GLM remains implementation owner. Repair the stale-result acceptance ordering with a discriminating actual-consumer control. Correct the48pixel acceptance instrument and count record. Preserve the qualified crop result instead of silently treating read1 as decoder truth. Then rerun the final functional selection and obtain fresh independent review. No new operator decision, tolerance, budget or policy permission is required.

This remains the raw-stream consumer checkpoint. Part10/instance and DICOMweb bridge, library window/invert/readout/region controls, folder consumer and UI, broader container/depth/chroma/order evidence, benchmark runner/comparison/instruments, corpus/oracle records and final graph/size/export/provenance integration remain open. A passing standing suite does not complete F-241.

Browser/GPU released immediately after the last functional command in `/private/tmp/S48-F241-CODEX-P14-GPU-RELEASED`. All functional commands completed and finally closed their own browser/server. No further browser/GPU command ran after release. F-282 may use the slot.

Only ignored build output, isolated diagnostic harnesses/logs, release marker and this unstaged canonical report were written. Author source, plan, index, commit and publication remain untouched. No nested agent, separate security suite, policy relaxation, quiet/timing acquisition, patient data, corpus/data, F-273 plan or prohibited source was used.
