# F265 shared helper independent source review, pass 1

Verdict: 2 defects, 0 smaller issues, 0 nitpicks in this bounded helper slice. No source closure yet. Normal prepared numeric golds and parser preservation are sound, but accepted finite inputs can still produce an unusable default time span or infinite grid spacings.

Frozen whole tree `0e9a36f8f8474a1f33738550cb85189221a01c2a` versus `add5422322d26567e5a90914a998db0650418489`, worktree `/private/tmp/ocelli-s48-f265-glm`. Exactly waveform.ts and waveform.test.ts. SHA-256 respectively `6de3695cd345bb3fc8ab8520dad4a8bcbfd0a44a57c1c9628ddae9af5ef6c976` and `932e519715d0523c694328c78c0fb1ab23815b510825f6e1ed0c1692963d49c1`. Blobsf7b806e58f74553badcfc1bf69a81b59f93147f7 and4fe418ff7e3ecde6874369e5f4f4b543ab917c48. Read approved Scope3, item8, AC18/29, prepared13 control review and author handoff. No tests or new probes executed.

## D1: valid recording can default to a zero or infinite time span

waveform.ts427-440 computes `latest + samples/fs - earliest` in that floating order without validating the resulting span. A valid one-channel header with samples1, fs1, offset9007199254740992 (exactly2^53) passes parser frequency/duration/final-time checks. Its duration is1 and its final sample time is the finite offset. Adding1 to2^53 rounds back to2^53 under binary64 ties-to-even, so the current default returns timeSpan0, rather than the full one-second fit. No malformed input or tolerance is required.

Use stable difference-first span arithmetic, `(latest-earliest)+duration`, and validate finite positive aggregate default span before returning a drawable view. Two individually accepted finite offsets of opposite sign, e.g.-1e308 and1e308 with one finite sample each, also produce an unrepresentable aggregate span. Preserve a named unusable-axis refusal rather than returning Infinity or inventing a shorter window. The normal mathematical full-duration formula and declared offsets stay unchanged. Add exact2^53 one-second positive plus aggregate-overflow negative controls through a valid parsed record where practical. These are source-derived desired cases, not an executed RED here.

## D2: grid pitch validation stops before overflow-producing operations

waveform.ts516-533 validates pxPerUnit only. Voltage100/500 multiplication and adaptive step doubling can still produce Infinity. All inputs in `(150,1000,"uV",1e308)` are finite positive and within the declared helper shape. pxPerUnit is finite approximately1.2e307, then both fixed-pitch products overflow. The adaptive call `(150,1,"",Number.MIN_VALUE)` has a tiny positive finite effective scale, but the unit-step ladder reaches Infinity before its product can reach8px, then returns infinite minor and major. There is no declared amplitude-scale bound that makes these finite inputs impossible.

Validate final pitches and bound the adaptive doubling before its step or resulting pitch ceases to be representable. Return the documented no-line/null disposition or a named policy, never pass Infinity to the future canvas grid loops. This needs no tuning of the8px floor or normal golds. Add finite-extreme amplitude-scale controls that distinguish final multiplication and ladder overflow from the existing early nonfinite-pxPerUnit guard. Source-only finding, no execution claim.

## Verified clean and bounded limits

The parser implementation and all29 parser controls are otherwise unchanged from its independently clean repair. No recalibration, unit coercion, image LUT, new export or full sample copy appears. The returned samples retain their caller-owned record. This slice still has no public index/serving claim.

columnExtremes documents the reviewed half-open[start,end) convention, min/max identity tuple, earliest ties and non-sample[-1,-1] sentinel. The finite scan ignores padding and does not replace it with zero. Exclusive-end, outside-column spike, reversed identity order, singleton, ties and NaN-only/NaN-separated finite fixtures are appropriate. Later draw must not connect finite extrema across an internal NaN merely because both are returned. The loop itself allocates nothing, but the tuple return constructs an array. Its future caller cannot infer zero per-frame allocation simply from the scan comment.

Normal grid arithmetic is correct: voltage1000uV gives12/60px, scale2 gives24/120, range2000 givesnull/30, range8000 givesnull/null. Pressure200 gives60/300. Raw6000 gives8/40, inclusive8floor correct. Adaptive30720 gives12.5/62.5. Time600px/10s givesnull/12,5s givesnull/24,1s gives24/120,100s givesnull/null. Helpers receive fitted fixed-unit group range and key, and do not perform hidden grouping, conversion, fallback or range inference. mV-first union/grouping and physical absolute grid positions remain later obligations.

Normal defaults implement the approved min/max-offset duration fit and neutral1/0/all-visible state, with displayScale carried but ignored. Default415/500 with offsets0/0.025 gives0.855, negative-0.25 gives1.105. The defects above concern finite-boundary representation, not those golds.

Read root direct results at `/private/tmp/F265-root-shared-helpers-checks/results.json`: frozen tree, pinned4.1.11, direct permanent units/lint/typecheck own0. Root reports46 passing units. Read independent helper results:13 prepared controls own0 with stable before/after hashes and adjacent fixture removed. These green controls establish their normal selected values, not the new extreme-input cases. Author's earlier17 failures from absent helper exports are setup/API absence, not semantic wrong-math RED or mutation sensitivity. No measured latency, timing, memory or RSS claim is drawn from any test-run output.

## Next readout interface clarification, separate from this verdict

Canonical consumer map1475 says the lane where the caliper drag starts owns its unit. The planned caliperReadout signature supplies p0/p1, not a separate lane argument. The next slice should explicitly derive the owning lane once from p0 and evaluate both endpoint times/values against that same lane even if p1 is over another lane. Define endpoint point coordinates as device pixels and retain the start lane for readout/unit, with empty unit for raw/UNCALIBRATED. This is a narrow caller-interface clarification, not a redesign of the renderer or a defect in the current helper source.

Remaining open: stable finite helper repairs and regressions, full draw/readout/caliper, quantity-group fitting, allocation discipline at the actual draw caller, NaN subpaths and ordered decimation, page/worker and producer lifetimes, public index plus serving closure, real browser/cross-target acceptance, size and measurements. No source edits, tests, native/browser/server/GPU/security/probes/gates, acquisitions or subagents were performed by this reviewer.
