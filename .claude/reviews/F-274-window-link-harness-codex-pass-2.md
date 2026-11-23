# F-274 window-link harness independent review, pass2

Verdict: 3 defects, 2 smells, 0 nitpicks. This bounded harness is not yet approvable for feature acceptance. Prior pass1's seven setup/ownership defects are repaired, but an unconditional AC14 consumer failure and missing functional qualifications remain.

Input: full frozen tree `0541be38ac566fac5c9e60a81c5485d4543c69ee`, sole changed path `examples/folder-viewer/tests/browser/window-link.mjs` against original `89f01131437c95be15431a04165f39b0fcd7c608`. Reviewed the entire harness, prior review, repair handoff, actual page helpers/globals, viewer process helper and canonical F-274 acceptance table. This is not a review of later backend fn implementation or feature acceptance. No tracked file was edited.

## D1: AC14 returns a Promise where its checker requires a string

In the `cross-kind-and-frames` case, the run result sets `faults` to an asynchronous reduce without awaiting it. Awaiting run does not recursively await properties of its returned object. `problems` immediately calls `obs.faults.split("|")`. Successful browser setup therefore reaches a TypeError and cannot produce a legitimate green AC14 result. A rejected cellFault read can also become an unobserved rejected Promise.

Await the collected fault reads before constructing the observation, preferably using Promise.all followed by an explicit string/array check. Ensure the checker rejects an absent or malformed observation explicitly. Labelled CPU composition of the actual frozen CASES source confirms the returned property is a Promise and the actual checker throws on split. The fake page does not stand in for product or browser evidence.

## D2: AC9's required reply function is never judged

The reset-pair-and-function checker validates the request function and the reply center/width, but never validates reply `x-ocelli-window-function`. A backend that ignores the copied LINEAR_EXACT function and retains the target's SIGMOID still satisfies this checker when its numeric headers and corner are correct. AC9 explicitly requires the reply function to name LINEAR_EXACT. Corners carry no function and cannot establish it.

Add the reply function assertion to the actual observation checker, preserving the existing request and center/width checks. The same labelled CPU check invokes that actual checker with a deliberately wrong SIGMOID reply and confirms it currently returns no problems. No pixel or browser behavior is inferred from this fake observation.

## D3: AC17 resets before requiring the prior frame work to settle

The per-frame-source case waits only for current frame1 plus a non-null frameWindows, then drops the cache and triggers Reset. The approved AC17 requires the per-frame list settled on `inflight.size === 0`. An inspect answer can populate frameWindows before its corresponding draw/prefetch completes. Remaining prior work can repopulate the cache after dropCache and before the Reset click, allowing the synchronous cache paint to make shownWindow agree with the new record before copyWindow executes. That weakens the intended distinction between record state and the last drawn state and makes the later mutation sensitive to transport scheduling.

Require the declared source/frame/list and idle native request state before dropping the cache. Retain the source's own post-Reset file-state request qualification. Do not replace the wait with a fixed delay. This finding is source-level causal analysis, not an observed browser race or a host-noise attribution.

## S1: AC4 collects but never validates the source corner

The drag case returns `sourceCorner` but its checker compares only the target corner with the source override. The plan requires both corners to read the dragged pair. Assert the source corner equals the same full expected line so the test cannot pass a stale source label while correctly copying the override. Preserve the during-drag target-request prohibition.

## S2: AC5 omits the explicitly required no-fault observation

The preset-availability case checks the skipped MR target's request count, state and corner, but never reads its fault. Those can remain unchanged while a new fault overlays the view. Add the MR target's actual fault to its observation and require it empty. The plan explicitly says the skipped target keeps its window/state/corner with no request and no fault.

## Repaired and verified source contracts

The page source path now resolves relative to import.meta.url, and VM evaluation ends in an object expression, so it can reach the actual desired-contract checks. Source records now include drawable monochrome metadata, proper no-window auto metadata, valid offered presets and the two-colour-record colour-state case. Desired expectations are retained, rather than edited to accept refused fixtures.

CLI selection now rejects viewer-only, missing, unknown and duplicate options and requires explicit browser mode plus a concrete executable path. It cannot silently report CPU success for the documented functional invocation. Navigation now reaches the real started viewer URL before case reloads. Setup disables window linking during cell assignment and explicitly reselects/asserts the declared source, addressing the prior active-cell and frame-navigation setup defects. The referenced globals and cell controls exist in the actual page.

The cleanup helper attempts every supplied action, reports secondary failures while preserving a primary thrown value, and makes an otherwise successful run fail on cleanup errors. Functional cleanup independently attempts browser, viewer and scratch disposal. Journal release/disposal attempt all held routes and unroute actions, with case cleanup errors retained as problems. The inherited startViewer/stopViewer process helper is not replaced by the CPU cleanup controls, and its actual process behavior remains part of later runtime qualification.

Synthetic metadata and dataset SOP classes now use the same selected class, and the fixture parser checks their relationship. Their small Part10/sequence writers use synthetic identifiers and sample bytes. Per-frame functions are encoded in Frame VOI LUT items, without a misleading top-level function. These are model fixtures, not full CT/SC IOD conformance claims.

The CPU controls execute the extracted actual page functions with real page helper bodies over explicitly controlled records. Literal expected pairs/functions, preserved override state, auto text, per-frame function, kind gate, preset availability and invert/geometry checks are meaningful for that bounded pure logic. The old executable body is a semantic negative with working helpers. Correcting sensitivity sets for null-override and combined invert/arrival controls does not change desired-state expectations. The dedicated empty-function conversion mutant retains that specific refusal control. These checks do not execute native fn production or browser rendering.

AC11, AC12, AC13 and AC18 belong to separate colour/page-contract/auto consumers in the approved plan and are not certified by this harness alone. In particular the full-window settle and source-owned auto Reset assertions in auto.mjs require their own composed review. Changed-canvas pixel acceptance is not supplied by the CPU controls. The harness's unchanged-pixel refusal/kind controls remain useful but cannot establish arbitrary new paint correctness.

## Evidence and limits

Own execution: one pure CPU script evaluating the actual frozen CASES source under explicitly labelled fake page dependencies. It confirms D1 and D2 using the actual run/checker consumers, without a browser, product module, native process or rendering result. Script: `/private/tmp/F274-harness-independent-consumer-check.mjs`, own exit0. All other work was immutable source/log inspection. Producer default selftest and CLI receipts remain separate reported evidence, not reviewer executions.

No Cargo, browser, guard, security/CSP check, probe, performance or encoding acquisition was run. No tolerance, baseline, source, index or tracked record was changed. Actual functional mode remains unexecuted at this freeze and needs a matched backend/binary plus final source repairs and independent review before feature acceptance.
