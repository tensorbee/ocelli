# F-241 C4b initial-loader evidence repair review

Reviewer: Codex /root/review_f241_identity. Author: GLM. **0D / 0S / 0N** after the receipt-only follow-up below. All three prior required-oracle defects and both wording/verification nits close. Bounded C4b source/CPU evidence is clean. No actual HTTP server/wasm/browser, memory or whole-feature acceptance is implied.

Reviewed immutable tree `c195030bc8cff4d13b89966fc3c76181f5986332` over reviewed `6cf40e0c8a7dc353917297cf2365766f752eb356`, with accepted C4a base bad6dff7. Worktree `/private/tmp/ocelli-s48-f241-dicomweb-identity-glm`, unchanged HEAD091c85ad/private plan d266. Exact delta: video.test.ts and one comment-only video.ts hunk,353 insertions and18 deletions. Runtime production code is unchanged.

Final SHA-256, independently calculated and matching working bytes:

- video.ts: `4adc709c6b0558f4aa72fe0828c44f0271e5374398a29db082f12afac01a76fa`
- video.test.ts: `dc7ce1eb6215c81dac7a15d4f5718c20c111b16c9928c63695835eeceb861b20`
- options.ts: `0b7f2f830ce79adca94f4b32d6ce14751500e3cd7b6eb104b34d5407c1bc14b2`, unchanged.

## D1 closed: mutation is before actual release

At `packages/core/src/video.test.ts:4164-4222`, heldStartWorker records start and answers nothing. The test first proves only start exists and fetch count0, then mutates studyUid/representation/fetch while ready is genuinely unreleased. After explicit ready, it requires the original fetch, URI URL studyUID and Accept while the deferred response is still pending. It mutates again before releasing that response, then requires one post and the exact original URI representation and full UID triple in the encoded envelope. It explicitly supplies the original posted id/intent response only afterwards to settle the loader. A request reread at either awaited phase can no longer pass through a mutation made after completion.

## D2 closed: counted pretransfer refusal and honest branches

The malformed/membership cases at4225 now share a counted canvas and require aggregate transfers0, factories0 and fetch0 across all cases. Any transfer contributes positively and cannot cancel another count. The new configuration case at4245 uses the same concrete transfer oracle. Invalid studiesServiceUrl reaches the actual bounded client and must be OcelliError InvalidOptions with its exact constructor sentence, not VideoControlRefused. Invalid force-cache is correctly classified as request-shape refusal, exact VideoControlRefused dicomweb/static message, not a claimed constructor-cache path. It is unnecessary to invent an unreachable client-cache refusal after the normalizer already rejected it.

Read sensitivity and restored logs. The deliberate early-transfer variant fails exactly the three transfer0 assertions, with actual aggregate values3,2,1 for the malformed/config/already-aborted cases. There is no setup/type/network failure masking them. The corresponding restored targeted run passes3,172 skipped. Author records own exits1 then0 and exact production restoration. The current immutable/working hash matches the final normal source, whose complete shipping delta remains comment-only. I did not execute or independently observe the intermediate variant/restoration.

## D3 closed: actual new initial cleanup paths

New controls at4544 onward target the initial loader rather than a handed-out C4a Source:

- Pre-ready startFailed arrives only after a recorded unanswered start and reports exact VideoError0/sentence. Owned and supplied-worker segments verify retained listener/own-handler cleanup and correct termination ownership.
- Pre-ready worker error and messageerror independently produce the proper terminal refusal, no HTTP/native open and clean startup subscriptions. Caller signal remains live under cleanup.
- Ready-then-held-HTTP abort records the real owned fetch signal and requires Aborted, removal of the user's listener, no native open/reopen after an injected response ignoring abort, no second fetch and owned cleanup.
- Ready-then-held-HTTP worker death requires its exact terminal VideoError0, owned signal aborted and caller signal still false, then releases the ignored-abort response and verifies no open/reopen plus zero retained own setup.
- Initial posted native15 at4722 requires the scripted own VideoError15/sentence, explicitly not OcelliError/CommitRefused, after an actual kind2 post under reserved1/1. Cleanup is owned exactly once and caller signal stays untouched. Fixture prose correctly limits the eight bytes to a transport fixture, not actual native decoding.

These are meaningful phase-specific CPU controls using the actual bounded client with controlled fetch and a fake worker. Existing supplied-factory mutation/ownership, caller-replaced-handler identity, C4a branch-sensitive encoder refusal and postthrow controls are unchanged. No new production parser or control seam is introduced. Promise/late-continuation handling remains the previously reviewed Source pipeline, with no fresh test-only source behavior required.

## Previous N1 closed: retained rather than transient setup

The source comment at2822 now accurately says an already-rejected startup dispatch can still have transient gate attachment/start post before catch. The renamed factory-abort control at4300 uses a recording worker and positively observes start, while requiring no native open/HTTP, no retained subscriptions/constructor handlers, zero user listener attachment and no supplied termination. The receipt is qualified accordingly. No canvas rollback is claimed and no runtime behavior changed to obtain the wording.

## N1 remaining: verification receipt scope and sensitivity values

`/private/tmp/f241-C4b-evidence-repair-record.md` labels `npx vitest run`,70 files/941, “Full core”. Its command/log is the full-repository CPU suite, not a packages/core-scoped941 result. Preserve that valid broader success under its actual scope. The prior scoped core count833 plus six added tests predicts839, but do not substitute an inferred count for the separate root scoped execution. Root's fresh scoped check remains separate evidence.

The receipt also says each sensitivity failure was transfer1 versus0. The raw log shows3/2/1 due to the deliberately shared counted canvas across multiple invalid loads. These are still genuine intended transfer assertions and strengthen no false-green concern. Correct the factual values or describe them as nonzero aggregate transfer counts. No source or test rerun is required for these receipt corrections.

## Evidence limits and disposition

Own git/Python source/hash/line comparisons and log reads exited0. Read the actual sensitivity failure/restored logs and full-repository941 completion. One ancillary search across earlier F241 logs returned unrelated matches and truncated output, and is not credited as variant provenance or verification. No tests, builds, browser, GPU, HTTP, artifacts, measurements, security checks, subagents or canonical/source/index edits were executed. Only this temporary report was written.

Author reports video175, full-repository941, typecheck/lint/four guards0. Root scoped-core/frozen Source/adjacent handler probes are separate and not claimed as reviewer executions. All prior C4a source fixes carry forward unchanged. Actual module/HTTP/browser, provider/C1 merge, artifact budgets, combined-memory/performance and whole F-241 completion remain later obligations.

## Receipt-only follow-up: final N1 closed

Verified the appended Coordinator factual correction. It explicitly distinguishes author full-repository70/941 from root actual scoped core839, and corrects sensitivity aggregate counters to3/2/1 while retaining the intended transfer-ordering failure and exact4adc restoration/targeted3-green qualification. Root result JSON records all7 own-exit0 checks and stable inputs at c195030b. These are root executions, not mine. No additional source edit or test run is required. Final bounded disposition0D/0S/0N, with all runtime/integration/memory acceptance limits above retained.

## Coordinator acceptance

Accepted bounded initial-loader CPU source at
c195030bc8cff4d13b89966fc3c76181f5986332, independent0D0S0N. Root scoped
core839, types/lint and4 normal guards all7 own0 with stable source/index:
/private/tmp/S48-F241-root-dicomweb-initial-loader-c195030b/results.json.
Root4 independent frozen-source startup controls also pass, including the
startup gate handling terminal error while caller-replaced error properties
survive, with no fetch/native open or supplied termination:
/private/tmp/S48-F241-root-startup-independent-probe/results-c195030b.json.
Author941 denotes full-repository tests, not scopedcore. Correct negative
aggregate transfer counters are3/2/1, with exact source restored. These
receipt corrections close the remaining factual nit without source changes.
No actual HTTP/wasm/browser or whole-feature acceptance follows.
