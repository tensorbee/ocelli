# F-241 benchmark checkpoint independent review

Result: **11 defects, 2 smaller issues, 0 nitpicks**. Revision required.

Reviewer: Codex review_benchmark_checkpoint. Author: GLM. Reviewed frozen tree `97a34cbd07dfe6f5eb891dbf746868aa784409f3` over accepted `3376bf9ce0501df09879db47e0a7de53bb465dba`. The checkpoint is explicitly unfinished author work, not a final completion claim. This report binds only that immutable tree and does not approve later repairs. The coordinator's separate page/seek/decode findings remain separate and are not counted again here.

The twenty-path delta was inspected through frozen Git objects. Executable review copies are under `/private/tmp/F241-benchmark-checkpoint-review`. CLAUDE.md, WORKFLOW.md, approved AC23 to AC25 and canonical DICOM expert instructions were read. The pinned MIT cornerstone3D 5.8.2 ESM entry and VideoViewport implementation were consulted as primary source. No prohibited source, patient input, native Cargo build, browser, GPU, actual timing, process RSS/HWM acquisition or security/CSP/gate suite was used. Existing root-authored metric/RSS primitives are not re-approved by this extension review.

## D1, the real comparison branch destroys its own context

`comparison_run.mjs` passes `contextRef: (value) => { context = value; }` to executeVideoComparison. That is a setter, but executeVideoComparison calls it without an argument as a getter while creating mp4Urls and repeatedly afterward. The first getter call assigns undefined. Reading its origin then throws before collection. Provide explicit getter/setter ownership or retain a real context object. The CPU probe invokes the actual private function, exposed only in the temporary review copy, with labelled fixture files and injected build services. It fails at undefined.origin, not a missing browser or fixture.

## D2, the actual reference page cannot be bundled

The page imports Constants from @cornerstonejs/core and uses Constants.ViewportType.VIDEO. The pinned ESM index exports CONSTANTS and Enums, and ViewportType is under Enums. The actual buildVideoComparisonPage also omits the browser shims used by the existing oracle build. Running this JS bundler on the frozen source fails on unresolved url and events imports before it reaches a useful page. Use the pinned public API and established browser build configuration. The bundle failure log proves the unresolved builtins. The installed ESM export list independently proves the incorrect Constants import, so those are not conflated as one observed diagnostic.

## D3, the comparison launches the wrong browser channel

launchVideoSide selects channel chromium for both sides. Approved evidence feasibility and AC25 require Chrome stable because the bundled Chromium lacks H.264. The subject runner correctly selects chrome, making the two routes inconsistent. The comparison record also does not retain the actual browser version and renderer per side, only library pins. Select and record the actual authorized Chrome channel and observed browser context. Do not infer hardware decoding from it.

## D4, the reference cannot evaluate its own embedded identity

The cornerstone launch path never installs window.__videoIdentity. The page therefore throws before reading any marker. Even after supplying the accepted reader, presentedIdentity reads only a64 by32 rectangle, while that reader also samples the neutral witness at48,48. The sample is outside the readback and fails opacity validation. Install the accepted provider on the reference side and include its complete read region with actual viewport mapping. Two CPU probes execute the actual page module body in a labelled realm, first demonstrating the absent provider and then the cropped neutral witness after deliberately supplying the provider.

## D5, the actual reference page and cine driver disagree

videoCornerstoneCineRun calls bench.play() without seconds, but the page's async play(seconds) waits setTimeout(seconds) and then pauses. With undefined it pauses immediately. The driver later calls bench.pause(), which the page never exposes. The CPU composition uses the actual serialized driver and actual page method bodies with labelled fake clocks and a stand-in viewport. It rejects with bench.pause is not a function. Give the driver and page one explicit play/pause contract and await real start failures. A mock bench that invents pause hides this seam.

## D6, first-frame observations lose their figure at collection

The real openClipFirstFrame returns first_frame_ms and identity. collectPreparedVideoComparison copies only observation.value into a trial. Consequently all first-frame summaries have no values despite valid actual endpoint data. The CPU probe composes the actual producer and collector with labelled page globals. It supplies a fake10ms physical endpoint, yet the summary median is undefined. Normalize the real result shape and retain the actual identity/endpoints in the raw trial.

## D7, memory repetitions are N total instead of N per side

The peak_memory loop performs metric.n iterations and chooses one alternating side each time. With N3 this produces two Ocelli sessions and one cornerstone session. Both summaries require N3 and remain incomplete. The existing image collector correctly interprets N per side. Use a balanced2N order and retain all N observations for each side. The injected CPU probe confirms the observed count2 instead of expected3, with no actual sampler started.

## D8, the emitted text uses the image renderer

executeVideoComparison obtains collected.text from renderVideoSummary, but discards it and calls safeOutputs, whose renderReport consumes the image record.metrics schema. The video record instead carries summary, trials and sessions. Its emitted text therefore omits the video tables and points readers at comparison.json rather than the video artifact. Use the existing safe arbitrary-text output path with the actual video renderer, preserving output checks. The CPU probe gives safeOutputs a labelled video record and demonstrates that video-hd and first_frame metric rows disappear.

## D9, a video attempt deletes existing image and colour evidence

The shared pre-run invalidation and failure cleanup lists unconditionally remove comparison.json/txt and colour-comparison artifacts as well as video artifacts before selecting the mode. A failed video run therefore destroys the previous image/colour result, contrary to the assignment's retained-output contract. Invalidate only the current mode's owned artifact set. The CPU outer-route probe creates previous image evidence, invokes the real failed video branch with injected services, and then receives ENOENT reading that image artifact.

## D10, actor ownership and failures bypass comparison cleanup

launchVideoSide never adds actors to context.actors. Outer interruption cleanup consequently cannot reach them. Startup has no rollback around browser launch, newPage, navigation or readiness, so a failure before actor return can strand an owned viewer or browser. Actor closes swallow errors and never mark context.cleanupFailed. The subject runner also skips native viewer stop if browser.close throws. Register ownership as resources are acquired, attempt every cleanup and invalidate otherwise green output after cleanup failure. This finding is source lifecycle inspection, not a claimed real process-leak observation.

## D11, the reference first-frame clock does not use its declared start

The definition starts cornerstone's first-frame clock at the video src assignment inside setVideoURL. The page instead assigns STATE.openStartedAt before RenderingEngine construction and enableElement, including that setup. The installed setVideoURL assigns videoElement.src only when subsequently called. The timestamp and its text therefore describe different intervals. Observe the actual src assignment or move setup outside the declared clock. The first paint must also be qualified as the current open's first physical source frame, not only a later drawImage timestamp. No real clock sample was acquired by this inspection.

## S1, the lint configuration exceeds the exclusive write set

The checkpoint adds a new root eslint.config.js block although the task excludes that file. It turns no rule off, so this is not labelled a disabled gate. Prefer narrow per-module declarations for actual page globals and do not declare an invented module helper as a browser global. The correction round should explicitly restore this out-of-scope configuration delta while preserving the accepted baseline.

## S2, the architecture sentence obscures the native conversion boundary

VIDEO_ARCHITECTURE places conversion and plane upload in a sequence that reads as worker conversion followed by upload. The real Folder route uploads decoded planes to the native process, converts there, then returns a preview raster to the page. Name those actual owners and transfers so the comparative cost explanation matches the measured path. This is a factual evidence-description issue, not a request for stylistic churn.

## Executed evidence

`probes.mjs` executes eight desired-contract checks over actual frozen function bodies with labelled fake clocks, fake pages, fake process results and tiny labelled filesystem inputs. All eight fail their intended semantic boundaries. Own command exit is1. They cover D1, D4 twice, D5, D6, D7, D8 and D9. The checks do not directly call a module function through a fake page.evaluate that retains its closure. Page callbacks are serialized into isolated VM realms where appropriate. The private orchestration export exists only in the temporary review copy and changes no function body.

`reference-bundle.log` records an actual JS bundler exit1 on url/events resolution. No real browser or native build followed it. `source-identities.json` records the frozen source identities and evidence scope. These negative controls are review evidence, not acquisition figures and not passing feature verification. No source, canonical review, sprint tracker, ledger or commit was changed by this reviewer.
