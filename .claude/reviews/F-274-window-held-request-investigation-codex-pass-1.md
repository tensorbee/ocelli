# F-274 adjacent window held-request investigation

The first observed failure is a stale harness assumption about transport completion. A superseded Lung trial can be aborted by the newer Bone commit before the held route is continued. The test then waits for a response that the canceled browser fetch is not required to produce. Do not remove the abort or turn that response timeout into an ignored success.

## Exact source and observation

Examined frozen tree `bca5956a475c3abe3c2a4bbfb4cc81b39de603fe`, its page lifecycle and complete held cases in window.mjs. The harness blob is `c8c29d41dcda76be45d7f94929d47cd99e46ae0f`, identical at base `82f0bc5a65388bfc6666b891e397a22d3263b4f8`. F-274 changes copyWindow and its record helper, not chooseWindow/showIndex/main request signal ownership. Inspected actual `/private/tmp/F274-composed-functional/window-browser.log`: own1 from the waitForResponse at window.mjs597, after its Lung/Bone sequence. Source identity plus causality does not replace root's separately planned actual base reproduction.

## Concrete abort chain

1. chooseWindow at page5259 increments windowChoice and creates its immutable trial. Its fetchGrey call at5280 supplies the viewport's existing `vp.mainAbort.signal` as the trial's signal, plus the source/choice still predicate.
2. Ordinary fetchGrey at3978-3990 retains that signal when creating requestGrey. requestGrey at4062 calls postPreview, which at2392-2393 calls sendPreview. sendPreview at2376/2378 passes this signal into the real fetch.
3. Lung is held before route.continue. Bone requests its own distinct preset cache key, can complete independently, and qualifies still before committing.
4. On ordinary Bone success, chooseWindow5304 executes commit followed by showIndex. showIndex3345 first calls `vp.mainAbort.abort()`, then creates the next controller at3373. That abort retires the still-held Lung fetch as well as previous main work. Bone can paint its just-completed cached result.
5. The test installs its response listener only after waiting for Bone, then releases the old gate and insists the old request respond. The fetch may already have emitted requestfailed for that precise request. There may never be a response event. The later listener also cannot recover an earlier terminal event.

Reset has the same chain directly: resetView changes state and calls showIndex5098, immediately aborting the prior controller. This is permitted retirement, not evidence that Bone/Reset incorrectly paints a stale frame. The final Bone or file-window pixel assertions remain required.

## Held-case census

| Case | Current stimulus and risk | Required qualification |
|---|---|---|
| observeOutOfOrderPresets575-599 | Holds the first request carrying any preset, waits a fixed200ms, presses Bone, then waits solely for a preset-matching response. | Hold the exact active file/frame0/Lung request and observe its terminal event before issuing newer intent. An observed abort is a distinct valid outcome. |
| observeHeldPresetThenReset627-651 | Same broad preset hold, then Reset/showIndex abort, then response-only wait. | Same exact request lifecycle qualification, with unchanged WINDOW1 corner and128/0 pixels after Reset. |
| observeHeldPresetDuringDrag666-699 | Holds Lung and releases while draftWindow still exists, before mouseup. scheduleLive uses the controller but does not itself call showIndex. | This can be a genuine completed old reply while a live drag is active. Keep the release before mouseup and require exact completion or explicitly observed cancellation. Verify current signal/lifecycle rather than assuming all held requests abort. |
| observeHeldLoad737-768 | Intentionally holds all no-preset previews of slice1, which includes thumbnail/prefetch. Assumes exactly2. Releases then installs a broad any-preview response wait and suppresses timeout. | Match file id/frame/window state, record every exact held request, distinguish its terminal result. Record that the displayed main pump actually wants/joins the held plain key before changing to Bone. Never count a neighboring prefetch as a held displayed trial. |
| observeHeldRegionThenPreset864-884 | Holds /region, presses Bone, releases and waits for a broad requestfinished. postRegion has no AbortSignal and applyRegion checks its still predicate after the extent awaits. | Preserve a genuine delayed-region completion. Qualify exact file/frame/region request and install terminal observation before release. Keep Bone83/0 and full expected corner after the region callback has resumed. |
| delayed observeTiles346-350 | Intentionally delays every /inspect for the separate tiles/list-fallback contract. | This is an explicit all-inspect delay, not a claim of one displayed preview hold. Keep this purpose separate. |

The held-load comment that pumpMain joins a held thumbnail promise has a real mechanism: ordinary fetchGrey shares pending jobs by cache key. A job owned by a thumbnail or prefetch may have a different signal from the viewport's main controller. Aborting the main controller therefore does not prove every joined job aborts. Conversely schedulePrefetch can retire its own controller. Exact per-request receipts are needed. Header matching alone must not be used to claim that a particular owner had issued the shared job.

## Contract-preserving repair

Before triggering each held case, read the active synthetic file id from filePosts and its actual frame, verify the intended CT row, and settle the preceding initial draw. Arm for exactly path/POST/file/frame/preset Lung, not the first arbitrary preset. Resolve an explicit held-admission promise from the route callback and await it before the next user action, replacing fixed sleeps and polling that can silently fail to hold the intended request. Store the actual Playwright Request object and its headers.

Register requestfinished and requestfailed observers before triggering the newer action, matching that exact Request object. Record response/status only if an actual response exists. The terminal record must say completed, aborted or unexpected failure. Accept cancellation only when the exact request has a recorded abort/canceled failure and the newer choice actually settled with the unchanged desired pixels, state and corner. An unrelated request failure or a wait timeout is not an abort receipt. Bound the terminal wait and fail on missing ownership evidence.

When releasing a browser route whose fetch is already canceled, the route action may itself reject. Do not swallow it generically. Classify it only against the already observed exact-request cancellation, preserve it as a cleanup diagnostic and still release every other held route. Unroute and browser/process cleanup must run even if the case's primary assertion fails. Register completion listeners before releasing any gate, not afterwards. Avoid changing an exact held count to a loose positive count without identifying which actual requests replaced the old assumed owners.

Keep final desired outcomes literal: Bone corner83/0 for out-of-order and held-load, WINDOW1 corner128/0 for Reset, manual drag state instead of Lung, and Bone83/0 after the late region. A green aborted-request case proves retired transport cannot repaint. It does not by itself prove the stale-completed-result fence.

To retain the latter independent guarantee, keep at least one actual controlled late-completion case. The existing release-while-dragging and non-abortable region path can supply real completion if qualified by exact receipts. If a separate old-preset-completion control is needed despite cancellation, explicitly label a page-side delivery barrier: for the exact synthetic preview tuple, await the real response and fully consume its actual bytes, retain headers/status, then delay delivery of a reconstructed Response until after the newer intent. This tests delayed consumer continuation over real native bytes without turning off production retirement or pretending a canceled route responded. It must record body capture before newer intent and actual release/continuation afterwards, restore the wrapper and verify final pixels. A route-level delay before native body receipt cannot guarantee this once the browser aborts.

## Scope and limits

This report is read-only source/log investigation. No tracked edit, Cargo, browser, security/CSP check, guard, probe, timing, memory or encoding acquisition was executed. No product regression is asserted from the timeout alone. Root owns actual base reproduction and final repair runtime proof. Existing F-27412-case, colour and auto observations remain separate and do not make this failed adjacent suite green. Link/preferences were not run after the batch stopped and are not inferred passing.
