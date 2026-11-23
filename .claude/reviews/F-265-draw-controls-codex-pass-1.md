# F-265 draw recording controls independent preflight, pass1

Prepared source `/private/tmp/F265-root-draw-controls/diagnostic.test.ts`, SHA256 `4725e0bf4f60058162ab5758bd6b060d0fa551629cf898eac896e4e365275777`, against final canonical clarification SHA824d3be2c72396a2ae19c7d275ba61f194a4cccb74cb84bd2dd28c1951a0159c. Fifteen unexecuted checks. Read plan and prepared tests only, without reading the moving renderer author source as an expected-value source.

**2 defects, 1 smaller issue, 0 nitpicks** in these test controls. Literal numeric golds and optional-output API are sound. Repair the mock/refusal oracles and remove unapproved stroke grouping constraints before execution. No tests, probes, builds, browser, measurements, security gates or subagents by this reviewer.

## D1. Unprepared refusal can pass with the wrong error and destructive canvas work

The unprepared test merely requires toThrow, which accepts any Error/TypeError instead of the approved WaveformRecordError with code waveform-record. Its untouched-canvas checks count only fills/strokes/text. Mock clearRect, transform and other methods are unrecorded no-ops, so a draw that clears the actual canvas before throwing still passes.

Record all context method calls, including clearRect/transform/save/restore, and require zero calls for this fresh unprepared context. Assert the actual exported WaveformRecordError type and code waveform-record. A missing-preparation failure should be distinguished from generic setup/type errors. Keep this control independent of the author implementation.

## D2. Black fill arguments do not prove clearing under the planted ambient state

The all-hidden case calls itself a clearing draw but records only fillStyle and rectangle coordinates. Mock state begins globalAlpha0.4, and fill records omit alpha/compositing. A production draw that forgets to establish opaque paint could leave old trace pixels visible while this test passes. The same gap affects the ordinary background check.

Record effective alpha and globalCompositeOperation for fills, begin with nondefault alpha and a real nondefault composite mode, and require an opaque black full-canvas background under the reviewed deterministic compositing state. Preserve the caller's original state on exit. This remains recording-state evidence, not a claim that a mock independently clears actual pixels. Do not discard the zero-visible no-trace/no-label assertions.

## S1. One white stroke per lane is not an approved batching contract

Several tests require traces().length1 or inspect only traces()[0]. The plan specifies trace geometry, styles and NaN path breaks, not how many stroke calls submit an equivalent full-resolution path. An otherwise correct draw can split connected segments into multiple strokes without changing the required geometry. Such an implementation would fail these tests for an unapproved reason.

Aggregate trace geometry across white stroke calls rather than require a single stroke. For finite coordinate golds compare the logical ordered segments, or normalize duplicated shared endpoints introduced by separate stroke calls. A simple flatten alone can retain duplicate boundary vertices and still overconstrain batching. Preserve move-versus-line gap checks so normalization cannot silently connect across NaN. Width3 must hold for every white stroke, not only whichever one happens first. No source batching requirement should be added merely to fit the test.

## Independently checked literals and scope

At150px/group1000uV, base scale0.12. Own min-500 gives baseline90 and sample-500/0/500 yields150/90/30. Scale2 and pan+10 yield200/80/-40. Hidden wide lane remains in the group, leaving the narrower min-100 lane baseline138 and coordinates150/138/102. These are selected original-channel values, not a centred-zero construction.

The flat-zero lane must not expand the group union. For finite lane[-0.2,0.2] the true union range0.4 floors to1, scale120, baseline approximately126 and endpoints150/102. Float32 encoding of0.2 introduces only sub-micro-pixel error, safely within the supplied five-decimal check, the wrong early fallback changes gain materially. mV-first[-0.1,0.1] normalized to uV against hidden[-300,300] gives range600, scale0.2, own baseline approximately130 and150/110 endpoints. The chosen tolerance covers Float32 representation without allowing the1000x/group-floor errors.

Amplitude grid is anchored at baseline90 with12px minors and60px majors, so major30/90 and minor78/102 are correct. At width300/span3 and timeStart0.05,0.2/0.4 absolute majors map to15/35, minor4px spacing is below the8px floor, and a view-left grid0 is wrong. Grid-off still requires baseline2 and trace. The small numerical phase allowance does not substitute for browser pixel evidence.

Caller-owned storage signatures match the approved optional extensions: fourth extrema tuple, fifth paper-grid object, third time-grid object. The tests require same-object identity and reset of stale extrema/skipped or refused pitches. Outputs are independently correct:3/-9/7 extrema1/2, empty interval-1/-1, voltage12/60, time300/1=>12/60 and300/3=>null/20. No expected value is computed from another production helper.

The recording proxy legitimately allocates test observations and uses deterministic text widths. That is instrumentation, not evidence of allocation-free production drawing or actual font metrics. These selected controls do not claim complete AC29 mixed pressure/raw coverage, browser canvas, DPR, producer ownership or measured memory. scope.json correctly records prepared/unexecuted status and fifteen checks. Execution remains pending corrected preflight.
