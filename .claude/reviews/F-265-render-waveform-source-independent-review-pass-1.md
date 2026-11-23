# F-265 renderer waveform source independent review

Result: 0 defects, 0 smells, 0 nitpicks. Approvable as the bounded renderer component. Page consumers and actual matched transport/canvas acceptance remain open.

Reviewed immutable tree `be8edeee858ba9e8310a99efc6952f07e260753e` over `8b7ec1a7380b45e290f64d83e808ab64f70d77b0`. Exactly render-worker.js and render-worker.test.ts change, under examples/folder-viewer/src, blobs `b9d533e7091fdb97de1a23c0e4662c539cb6b6cd` and `695aa7ea3c58072239c22036cbbeccae13819aab`. Read the handoff, approved worker protocol, actual-device-extent clarification and existing shared waveform providers. Page/decoder/Core/native paths are unchanged.

## Stage, source and show authority

Activating stages validate native sourceKind0/1 before binding or source mutation, alongside existing decode ownership. Port-only bootstrap retains its earlier behavior. Stage/show use the existing render generation and bounded intent counter. Wrong waveform frame is refused before advancing intent or clearing valid publication. Image commands and Settle are refused for waveform ownership even before data arrives, and the image ring timer is disabled. Image stage replacement rearms the existing ring path.

Waveform port data first qualifies the owned decode generation, current source kind and nonterminal/empty retained state. Exact envelope shape, safe nonnegative acquisition ID, frame0, ArrayBuffer and bound then apply before parsing. ID0 and even IDs are correctly accepted as correlations, not rejected by the normal allocator's odd convention. The acquisition ID never becomes page show authority.

The shared leaf parses one owned record and requires actual positive-u32 parseCount. It derives shared default view and prepares the same sample/header view against the retained native-bound canvas context. It retains one record/view/metadata owner without native image stack/sample upload or a full sample copy. A late valid same-source record can answer the current outstanding renderer-issued show, or remain retained without publication until a later actual Show. Relay checks the current intent/decode generation and uses the miss's pageId. No numeric ID ordering or unbounded issued-ID history is used.

Wrong-generation payloads drop before parse. Once a valid record exists, later valid or malformed duplicates do not replace or terminally invalidate it. A sole malformed current-source delivery terminally retires waiting authority and emits exact source-refused with current render and decode generations and a closed static code. It does not borrow a show ID or intent. Async leaf import is followed by captured source checks, and the shared operation tail prevents another operation from partially adopting its state while waiting.

## Plain metadata and actual extent

READY metadata carries only bounded ordered label/unit/status rows and actual parseCount, plus a copied scalar/boolean view snapshot. UTF8 aggregate and channel count reuse the shared header allowance. The strict outer waveform relay adds actual positive-u32 boundCanvas width/height, not CSS-times-DPR guesses, stale placeholder dimensions, image facts or sample bytes. An unusable extent refuses before ready metadata or draw. Page input cannot override these dimensions, and successful draw ACKs do not add them.

The actual OffscreenCanvas from the single native bind is retained, and its same2D context is prepared once per newly acquired record. Shared preparation remains outside drawing. Resident metadata snapshots copy visibility/scalars so later view mutation cannot alter an earlier relay. Release/replacement/poison drop source data and publication authority while keeping the reusable spawn canvas/context as intended.

## Draw and consumer boundary

ecg-view requires the current waveform publication/frame0/render generation/intent. Full view/point/caliper shape and numeric domains are checked before mutating source-owned reusable view. Visibility must contain an actual boolean at every slot, so sparse arrays fail. Readout/caliper points are exact finite device coordinates or explicit null. Source/point schemas reuse shared providers rather than duplicating duration, calibration, lane or sample arithmetic.

Only shared drawWaveform returning literal true leads to the plain drawn ACK. False or context/provider throw retires record and publication eligibility and cannot later resume from another view batch. Invalid request fields instead refuse before touching record/canvas and allow valid retry. Readout and caliper then use the same current view/header/samples and actual owned extent. Shared parser/input invariants bound their channel and numeric outputs, with NaN/padding producing null and raw units remaining empty. ACK transport is outside the provider-failure catch, so post failure is not misreported as a malformed source.

Native image configure/cache/commit/publish arms are bypassed for waveform. Incoming image frame/facts are ignored under waveform ownership, and the disarmed ring contributes no image polling. On replacement with image kind0, the existing image stack/cache/commands/settlement path resumes. No rebind, extra scheduler, adapter resolution or GPU context is introduced. Reserved resize remains refused and AC28 is explicitly open.

## Controls and evidence scope

New actual-worker controls cover literal800-by600 native canvas output versus stale300-by150 placeholder, exact plain READY/ACK keys, prepare once, actual shared true draw, no page buffers, current/old show correlation, acquisition before a miss, zero/even IDs, stale generation/kind drop, bad duplicate retention, source-terminal malformed delivery/restage, parseCount/extent admission, complete view validation with retry, literal1s/2mV start-lane caliper, raw units, padding null, shared no-touch false draw, thrown context retirement, release/late packets, image suppression before data and image restoration. Existing image cases retain their golds while supplying the new explicit kind0 stage field.

The handoff attributes321 units across five files and scoped static checks with stable source identities. Earlier correlation-restricted receipts do not certify this final source and are correctly separated. This reviewer performed no tests. Mock OffscreenCanvas/native fixtures and RuntimeError/probe-named unit controls are not real WASM transfer, physical canvas, actual trap or security evidence.

The current page does not yet supply sourceKind to activating renderer stage or consume waveform READY/ecg-view/source-refused. Thus the new stage contract is intentionally unintegrated until its page consumer lands, including for normal image activation. Pending-Display local-input fences, remote ECG controls/lifecycle, actual matched transport/browser and reviewed resize preflight remain required. This component alone does not accept remote ECG, all F-265 or the sprint.

Read-only exact Git source review. No product/worktree/index edits, builds, tests, native/browser/security/performance/measurement/GLM execution or nested agents. Only this report was written.
