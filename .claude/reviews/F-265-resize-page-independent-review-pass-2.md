# F265 page resize independent review, pass 2

Result: **0 defects, 0 smells, 0 nitpicks. Pass 1 D1 closed.**

Reviewed immutable repair `6108b6b72f9809ebc4460fc4128b1bca23c9ceef` over `576eccf2f363bf22612b71333502ea6369abc69a`, exactly page.html and page-remote.test.ts. Page blob is `6d5d8a07`, test blob `d5204415` in the frozen diff. Full prior page source review remains applicable.

remoteClearWaveformInput now captures only a queued resize belonging to the same owner, waveform and exact geometryPending object. It clears UI/points and advances the existing monotonic choice, then retains that geometry batch under the new choice only if the source/pair remains live, no failure exists and render/decode generations and intent still match. The existing RAF remains the only scheduler. Resize has no point outputs or captured old UI field to revive. A detached old toolbar still fails its per-build UI identity check.

This specifically repairs the unsent branch without weakening the admitted finalizer path. Actual setActive away/back before RAF now leaves one eligible resize, which can finish and restore input. The added control invokes actual active-cell functions, proves the old callback cannot change the view before or after completion, adopts the qualified geometry and proves the rebuilt toolbar can issue a new current view.

Source retirement remains distinct. remoteShutdownOwner calls this input cleanup, then retires the waveform/owner and drops pair.batch/cancels its RAF. The new Show local positive confirms an unsent resize is not sent and does not update physical bounds or carry into another source. Canvas fault similarly clears the pair immediately after input retirement. Hidden geometry overwrites pending geometry and clears its batch before input cleanup, so it is not accidentally preserved as visible work. Current failure blocks retagging through frameFailed.

Root receipts report the exact new ABA control failing semantically against576 and passing against6108, plus the new unsent Show local positive and full427 scoped controls/static checks passing. No old numeric gold or tolerance changed. This reviewer performed immutable source inspection only, with no source/index edits, runtime/tests, compiler/native/browser/GLM execution, measurements, security work or nested agents. Bounded page source approved. Actual matched renderer/page browser resize and AC28 acceptance remain separate.
