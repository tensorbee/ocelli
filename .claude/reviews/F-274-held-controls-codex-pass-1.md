# F-274 held controls independent review, pass1

Verdict: 0 defects, 0 smells, 0 nitpicks in the bounded held-request repair. The source is approvable for the coordinator's matched functional execution. This report does not replace that execution or accept the whole feature.

## Exact input

Reviewed immutable full tree `96a1910c8c6b4fed6eb83df0a5893f1a31fc35cf` against reviewed `bca5956a475c3abe3c2a4bbfb4cc81b39de603fe`. The only changed paths are window.mjs and window-link.mjs. Complete diff and the new helpers/consumers inspected. The former's blob is identical to the repair author's handoff tree `e608a9c883bf16da0fae9fa5f1f0b1f8a8b41d54`. The latter change is comments only, replacing obsolete unexecuted-status prose with bounded CPU/native-provider/functional prerequisites. No product, fixture producer, expected byte, tolerance or gate implementation changed.

Read the repair handoff, its labelled CPU source and receipts, the previous read-only investigation, actual page request/cancellation/commit paths, and the verified-base reproduction receipt. The reviewer authored the investigation, not this production test repair or its CPU controls.

## Exact request admission and retirement

heldRequestMatches constrains path, POST method, posted file id and frame plus the intended preset or plain/default-index state. The all-inspect option is explicitly a separate broad-delay mode. A different file/frame/preset cannot satisfy a displayed preview hold. The active tuple requires actual synthetic CT file0/frame0 before arming the Lung controls. The held-load case separately selects actual CT file1/frame0.

holdRequests registers requestfinished/requestfailed observers before routing or newer intent. Entries retain the actual Request object. Terminal handlers compare object identity, so a different request with identical headers cannot settle the held request. Admission is an explicit observed promise instead of a delay or polling fallthrough. Both admission and per-request terminal waits are bounded and fail. A completed terminal requires an actual response, and consumer checks require status200.

The failure classifier accepts only explicit abort/cancel spellings, rather than matching any error containing ABORTED. Thus ERR_CONNECTION_ABORTED remains unexpected failure. A route action rejection is tolerated only after the exact same request's observed aborted terminal and is retained as a release diagnostic. Missing terminals, arbitrary network failures and response absence cannot become a green cancellation. Handlers retain their rejected action for receipts and cleanup even though an auxiliary catch prevents premature unhandled-rejection reporting.

Release opens the gate for every held request. Disposal attempts all retained actions, unroutes in finally and removes both listeners even when cleanup fails. The containing observers independently attempt hold disposal and browser closure. heldCleanup preserves an already recorded primary thrown value, reports secondary cleanup errors and rejects an otherwise green run on cleanup failure. Timers are canceled on settled terminal/disposal. A pre-route attachment failure removes listeners and cancels admission. No catch converts an observation timeout to success.

## The six repaired consumers

Out-of-order preset and held-preset-then-Reset now require exact Lung admission before newer intent, then an actual completed200 or observed cancellation receipt. They retain the literal Bone83/0 or WINDOW1 128/0 physical samples and expected corner. This correctly accommodates ordinary showIndex aborting the old shared controller. It does not claim that an aborted request completed late.

The drag case releases before mouseup only after proving a draft is active. Its receipt checker requires actual completed200, so cancellation cannot stand in for the delayed-completed-preset control. It then waits for request/main settlement before releasing the drag and retains the final manual/non-Lung state assertions. The real page's window-choice/draft qualification remains the stale result boundary under test.

The held-load case settles the initial main/inflight work, invalidates the cache and cancels auxiliary work, then holds only middle-file/frame0 plain previews with default index0 represented by the omitted/empty header slot. Navigation changes the displayed image to that file. Positive mainBusy plus inflight membership of the actual current cache key is required before Bone. A leftover unrelated neighbor prefetch alone cannot satisfy that displayed-key condition. Exactly one held request is required rather than retaining the old unsupported two-thumbnail/prefetch count. No physical Bone sample or corner expectation was relaxed.

The region case preserves its distinct non-abortable transport behavior. It admits the actual active synthetic file/frame region request before Bone, requires completed200 and yields through page frames after network completion before final settled physical Bone validation. It preserves the existing absent-library branch. A cancellation cannot qualify this actual late-completed-region control.

The delayed-tiles case remains explicitly an all-inspect delay. It now requires four physical canvases and four own B labels, with no vacuous every over an empty list and no swallowed wait timeout. Its collected terminals must carry file/frame headers, have valid retirement receipts and include an actual completed200. The prior interim/final tile sample gold is retained. It is not described as a single displayed-preview request hold.

settleHeld observes the actual expected corner and, where specified, the two physical gray samples in one page predicate. A visible fault ends waiting only so that the immediate sample can reject it as a product fault. The fallback does not count a fault as green or suppress a timeout.

## Evidence and execution boundary

Inspected the labelled CPU protocol controls and their producer own0 receipt. They exercise tuple mismatch, actual object identity, completed200, observed cancellation with release diagnostic, connection-aborted refusal, missing terminal timeout, listener cleanup and primary-preserving comprehensive cleanup. Their fake page is explicit and contains no browser, server or native execution. These controls qualify bookkeeping, not real browser cancellation spelling/order, actual drag/region continuation or native rendering.

Inspected `/private/tmp/F274-window-base-reproduction/observed.json`: the unchanged observer on verified82f0 base, served page hash recorded and numericCopyfalse, reproduces the same response-only line597 timeout. That is separately executed root evidence supporting an existing observer failure. It is not a candidate-browser pass or a generic assertion that all adjacent failures are pre-existing.

At this source review point root owns the verified candidate-binary selection and full window/new-window-link/link/preferences execution. Their results are not inferred here. The candidate must preserve its exact source/artifact/page identity, actual terminal receipts and complete cleanup outcomes. Pure injected CPU controls cannot certify those facts.

No Cargo, browser, security/CSP check, guard, probe, performance, memory or encoding acquisition was executed by this reviewer. Own work was immutable source/hash and receipt inspection. No tracked file, index, canonical record or artifact was edited. No feature or sprint acceptance, measurement claim or merge authorization follows from this bounded source verdict.
