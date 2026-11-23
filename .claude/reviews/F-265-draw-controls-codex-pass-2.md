# F-265 draw control repair preflight, pass2

Read-only source `/private/tmp/F265-root-draw-controls/diagnostic.test.ts`, SHA256 `68f41551d102ea371a41179d2017ad1f142296a237fbda066bb96a778bae70e1`, against final canonical draw clarification824d3be2. Fifteen controls remain unexecuted. No renderer author source read, no execution, product edits, builds, browser, measurements, security checks or subagents by this reviewer.

**0 defects, 1 smaller issue, 0 nitpicks.** D1 and D2 close. S1 remains partially carried: flattening paths removes the one-stroke assertion but still overconstrains a valid split stroke.

## S1 carried: shared endpoints are duplicated when equivalent segments are stroked separately

tracePoints now concatenates every white stroke's points. A correct connected three-point polyline can be stroked once as[M(P0),L(P1),L(P2)] or as two segments[M(P0),L(P1)] and[M(P1),L(P2)]. The current flatMap gives[P0,P1,P1,P2] in the second case. Exact three-coordinate assertions still fail even though the logical geometry is identical. Narrow and mV tests inspecting only points0/1/2 would likewise compare duplicatedP1 against the expectedP2.

Normalize the finite-gold geometry by logical segments or remove adjacent identical-coordinate shared endpoints before those coordinate assertions. Preserve ordering. Do not apply such normalization to the independent NaN gap test, which must keep its raw[M,M] assertions and detect accidental connecting lines. Continue requiring nonempty trace output and width3 on every white stroke. This is a test-only interpretation fix, not a new source batching rule.

## Closed findings and unchanged golds

D1 closes: actual WaveformRecordError import and code waveform-record are checked. The mock now records every supplied context method call and property write. The fresh unprepared case requires zero operations, so clear-before-throw, transform/state mutation and generic type errors no longer pass as the named no-touch refusal.

D2 closes for the identified stale-alpha/compositing counterexample: initial alpha0.4 and composite xor are distinct from required paint state. Fill records include effective alpha/composite and arguments. The all-hidden case requires an opaque full-canvas black rectangle under source-over/copy and rejects a subsequent clearRect as its final fill/clear operation. It retains no traces/labels. The caller-state check also restores both planted alpha and composite. These are recording-state observations, not proof of actual canvas clearing pixels.

All numeric coordinates, unit fitting, grid phases, thresholds, tolerances and optional output-storage assertions are unchanged from independently reviewed pass1. Trace-width validation correctly checks all white strokes and nonempty trace geometry, preventing vacuous every() success. Structural mocks may allocate their logs, with no claim that these checks measure allocation-free renderer execution. Scope remains command/coordinate preflight only and no renderer/browser acceptance follows.
