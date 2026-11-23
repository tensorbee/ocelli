# F-241 Folder page controller design review pass 1

Result: 1 defect, 1 smaller issue, 0 nitpicks. Clarifications required before implementation grant.

Reviewed canonical plan SHA-256 `3536ee3881de689452bc8556697c067424320da310f781fd4b3ac12740432750`, final section `Folder page controller and consumer completion, 2026-11-18`, starting line1818. Compared the actual frozen38a86/f351 page call map, accepted f351 worker/controller transport and library timing code, and approved native C3/C4 contracts. No page implementation is being reviewed or accepted.

## D1: Readout restoration has no safe place in the single foreground queue

Locations: plan lines1848 through1855 and1899 through1903.

The design allows one replaceable newest queued foreground intent and separately requires native restoration for accepted painted-frame readout and measurement. It does not classify those restore turns. The actual page has an independent pumpMain render loop and sendValue readout loop, while navigation intent can name5 and the accepted retained bitmap still names3. If readout restoration is treated as another foreground intent, hovering the retained3 bitmap can replace a queued explicit show5 or window trial. The discarded render receives an AbortError and pumpMain retries, making readout and navigation compete rather than giving explicit render priority. If the readout instead gets an uncounted queue, it escapes the seven-item auxiliary bound.

Concrete missing rule: only render/navigation/window-trial work should use the replaceable foreground slot. Painted readout/measurement can first try already held native data while its accepted painted identity remains current. It must not start another want or decoder over a queued/current explicit render. Restoration should wait and requalify after the render or return unavailable. Count queued readout/measurement restore work in the same seven-item auxiliary total and refuse excess work rather than growing a mark queue. Historical undisplayed marks remain held-only. Add the controlled retained3/queued5/hover-or-mark case, requiring5 to remain queued and win publication without a restore retarget from3.

Root confirmed this intended policy during review. It must be stated in the canonical amendment before the implementation grant.

## S1: The loop cadence sentence inaccurately claims an existing Library rule

Location: plan lines1928 through1934. Actual accepted f351 packages/core/src/video.ts, sequencePeriodPts at1892.

The Library implementation takes the range's final adjacent delta when to>from and uses the stream average delta for a singleton range. It does not search for a last positive adjacent delta. The draft's wording leaves the Folder singleton policy, nonpositive final delta and possible backwards positive-delta search ambiguous while claiming the same Library behavior.

State the Folder rule explicitly: multi-sample wrap uses only pts[to]-pts[to-1] when positive, without searching earlier intervals. A singleton Folder range uses named slider fallback, a deliberate caller policy different from the Library's average fallback. Nonpositive timing stays named fallback. Keep Library behavior unchanged, BigInt subtraction before bounded numeric conversion and the existing ordinary-image timing. Root confirmed this intended clarification.

## Remaining design challenge

The fixed nine owners and page-lifetime issue counters correctly survive viewport record reset, hide and worker replacement. Exact Worker/lifetime context protects startup/open replies before a full tuple exists and reused native epoch1 afterwards. Native classification before grouping closes the false ordinary-colour gate, while Held0 policies remain distinct. Shared immutable source metadata keeps declared facts separate from actual table identity.

The new private folderRetarget command fills an actual cache-hit cancellation hole: a hit can retire a prior JS show/upload without invoking another native decode. Full tuple/source qualification and lower/changed-equal refusal preserve valid older work from malformed supersession. An old Rust copy may finish, but the accepted worker callback has no old owner and refuses its upload. Native reservation and browser abort remain independent.

One active producer turn through the native consumer response, sequential mixed-file tiles, bounded prefetch, and explicitly held-only named thumbnail unavailability compose with existing page consumers without another decoder pool. The synthetic window trial needs its real originating cell, because its existing temporary view has no cell. Completed grey sharing is distinct from cancellable slot authority. Native cache misses must restore through a new want even when a page grey or decoder history exists.

Source replacement and true410 repost require a still-current unchanged File and notification to other cells using the old FileId. A changed or closed File cannot be reposted. Accepted painted identity is separate from navigation intent, allowing retained old bitmap, labels, marks, spacing and readout to stay aligned through pending or refused video. Named failure must not enter the existing showFault branch that hides the retained stage or silently advance cine.

Timeout41 after current42, including pending42, is correctly inert. Only a current full tuple and worker context can issue a higher release. Exact release-operation acknowledgement qualification prevents late success/failure from poisoning newer work. Hide/reset/pagehide dispose owned workers and waits while retaining counter marks and the existing final page-forget beacon. Final actual multi-cell/native HTTP/Chrome controls and intended identity mutations remain necessary.

No product or index changes, tests, builds, runtime, browser/GPU, timing, performance or memory acquisitions occurred. The exact reviewed canonical SHA was checked before writing this report.
