# F-265 local waveform controls independent review, pass 1

Result: 5 defects, 0 smells, 0 nitpicks. Not approvable yet.

Reviewed immutable tree `a22489df77fadadda5e3ed8684295ae1fb277e8b` over `a8af54422237fc8fe2f1de924f4f018c8fafb35c`, exactly page.html, page-waveform.test.ts and browser/waveform.mjs. Frozen blobs are respectively `a9f02afd938301c685f51c235fa36c061ad89b3f`, `a5a7c4df2033e89b2e692a247447739aa1f4c096` and `f3fc6900286a81234811ac647655bbbb2f02dc29`. Canonical F-265 plan blob read: `d9bdce910baa9e92d2354fa42fb28e15bcd882f3`, particularly Scope7, AC17, AC19, AC20 and the shared draw-result/lifecycle clarification.

## D1. Wheel factor discards the approved delta magnitude

signalWheel at page.html:4547 uses sign alone: every negative delta doubles and every positive delta halves. Scope7 specifies `2 ** (-deltaY / 400)`, with negative400 doubling. Negative1 therefore must not double. The new CPU and browser controls explicitly use negative1 and assert2, pinning the wrong behavior. Root confirmed its assignment's two-step suggestion was mistaken, not a replacement for the canonical rule.

Use the approved delta-dependent factor with finite positive candidate checks and the existing correct pointer time anchor/axis precedence. Update literal controls to negative400 for2 and add a distinct smaller magnitude that cannot pass sign-only logic. Preserve old gold history rather than changing the plan. Keep any existing delta-mode policy explicit.

## D2. Hover dispatch reads the active waveform over a different cell

onPointerMove at :7233-7235 selects activeViewport's signal and returns before viewportAt/pointReadout routing, even when no signal gesture is captured. A waveform can remain active while the pointer moves over another cell. signalReadout then maps that other cell's coordinates through the active waveform canvas. The shared snap helper clamps out-of-range x, producing a plausible endpoint value from the wrong cell. Wrap pointerleave does not fire when moving between its cells. It also prevents ordinary image hover in the other cell from reaching its normal readout path.

Distinguish captured gesture routing from uncaptured hover. Captured waveform drag may continue outside its canvas under its exact owner/pointer/epoch. Uncaptured hover must use the actual canvas/viewport under the pointer and retire the active waveform readout when it no longer owns that pointer location. Add a two-cell actual onPointerMove control, not only a direct signalReadout helper call.

## D3. Point readout omits the required channel name

signalReadout at :4537-4538 prints time, value and optional unit only. AC19 explicitly requires the channel name. The shared result already supplies the owning channel index and the retained header supplies its label. Render that source-owned label with the existing time/value/unit result. Preserve no-sample behavior and raw/UNCALIBRATED empty units. A literal offset-channel fixture should assert its label plus the independently derived absolute sample time/value, rather than compare output only against the same helper.

## D4. Point readout survives a change to its time or channel geometry

signalPointerMove calls signalReadout at :4572 before applying pan at :4595-4598. Its displayed numeric readout therefore describes the old time mapping while the queued canvas uses the new mapping. signalWheel and channel visibility changes likewise alter timeStart/timeSpan or lane membership but clear only caliper state. The prior point readout can remain visible for a sample no longer under the stationary pointer or a channel that has just been hidden. Resize's caliper retirement does not clear owner.ui.readout either.

Clear or re-evaluate the point readout for the new qualified view outside the RAF draw. Preserve captured caliper's shared start-lane semantics separately. Add controls beginning with a nonempty readout, then pan, time zoom, hide its channel and resize, asserting no old time/channel/value remains represented as current. The existing ordinary image pan path deliberately places its readout after layout, which the new waveform path currently reverses.

## D5. Hiding a cell can strand first-draw readiness and owner references

setLayout at :9720-9732 hides a viewport and increments its loadToken but never retires its signal request/owner. If showLocalWaveform has prepared its record and queued first RAF, it is awaiting owner.ready at :4739. The RAF's signalCurrent guard now fails because loadToken changed, so the callback returns without resolving that promise or retiring owner/context/input references. A pending response/read can similarly lose current eligibility without its owned abort/cancellation path running. This is an inherited adjacent first-slice lifecycle gap, exposed by the new controls' hide/owner obligations, not a new calibrated-value defect.

Retire waveform request/record/RAF/input ownership explicitly on hide before token invalidation. Retain only the existing lightweight local series/selection state needed for later reopening. Do not let hidden first-draw ownership wait forever. The existing remote keep-record suspension is a distinct intentional policy and must remain intact. Add a deterministic actual setLayout test with first RAF held, then hide, await false readiness, check record/capture/UI retirement and verify late RAF or response cannot paint. Reveal can reacquire through the normal local selection path under current tokens.

## Other inspected behavior and evidence scope

Calibrated point/caliper numbers come from the actual shared providers with raw device coordinates, channel start-lane ownership and no duplicate DICOM calibration or trace arithmetic. The synthetic501-sample500Hz endpoints .5 and negative1.5mV support absolute1s/2mV. No separate finding is raised about raw SVG endpoint placement: the plan clearly requires snapped numeric endpoints but does not independently specify snapping the visual line itself.

Control listeners qualify the captured owner and active viewport. Stale replacement listeners fail current source guards. Calipers/captures are cleared on pan start, scale/time changes, visibility and resize, and full input ownership is cleared on retirement, active-cell change and remote suspension. The retained record/view can be restored after remote release through the existing no-refetch path. Image gesture retirement now also runs at first actual waveform commit, closing the asynchronous-load entry gap while preserving other cells. Unsupported image/annotation controls receive the named refusal, while source selection remains allowed. These positives do not close the specific hover/readout/hide findings above.

The new browser source preserves prior trace/image-return golds and adds real controls and a calibrated native fixture. It is unexecuted for these additions, and its negative1 wheel assertions currently encode D1. Prior accepted browser receipts predate this control slice. The author reports358 CPU units/static checks passing, but those are not independent executions and do not prove missing compositions or fix wrong wheel expectations.

Read-only frozen source review. No product/worktree/index edits, test/native/browser/security/measurement/GLM execution or nested agents. No actual new browser controls, physical caliper/pan/resize or whole F-265 acceptance is claimed.
