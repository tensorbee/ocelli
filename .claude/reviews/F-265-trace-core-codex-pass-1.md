# F-265 A2 prepared trace core independent source review, pass1

Frozen full tree **ccecc2aec7926142f6a8a7b3650d2b7c1528abfb** over accepted storage tree127c50adec00b36c396ebf6c025d25b4da0436e1 in `/private/tmp/ocelli-s48-f265-glm`. Author is the separate Codex implementation agent, not this reviewer. Read immutable full two-file delta, author handoff/receipts, canonical Scope3/S8 and final clarification824d3be2. No execution, tests, probes, product/index changes, builds, native/browser/GPU, measurements, security checks or subagents by this reviewer.

**0 defects, 0 smaller issues, 0 nitpicks** within the intentionally partial A2 source. Root independent replay remains required. This is not complete renderer, browser, measured-allocation or F265 acceptance.

## Record/context ownership and preparation

The outer WeakMap uses the original header identity and the inner WeakMap uses context identity. Prepared values borrow the exact sample view and hold only bounded lane/group metadata and reusable scratch, not a full sample clone. No global last-record reference or context-only strong owner retains a replaced buffer. Prepared values do not need a strong reference back to their original header. Independent header/context combinations remain separately installed. These are source ownership properties, not a forced-GC experiment.

Preparation checks the necessary header/text/count bounds, actual sample shape, sample finiteness or declared padding and finite usable time axes before context operations. It builds its validated scalar/channel snapshot only during preparation. Unit groups and min/max scanning are likewise preparation-only. It measures labels with explicit14px monospace inside saved/restored context state and invalidates the context binding before attempting metric completion. Failed metrics therefore do not install a half-prepared record. An explicit owner reprepare is required for changed record/context/font environment. Ambient font is not an identity guard. The immutable-installed-input precondition remains important: in-place header/sample mutation is not promised to be detected.

Draw checks matching original header/context/sample identities and current sample length before touching canvas. Missing or mismatched preparation produces named waveform-record. It does not silently prepare or allocate. Invalid view/style/dimensions and nonfinite mappings return before canvas operations. Validation is bounded before sample loops. All-hidden remains a valid opaque background clear and avoids visible-count division, even when trace x scaling would otherwise be unusable.

## Units, group fit and exact placement

The closed voltage factors1/1000/1000000 map only uV/mV/V into uV. Empty or status-marked UNCALIBRATED returns an empty own unit first, keeping raw factor1 regardless of a nominal voltage code. Other calibrated codes form exact-string groups. Every lane, hidden included, contributes zero-inclusive unexpanded finite extrema. PaddingNaN contributes no value. Flat fallback occurs only after group union, followed by range floor1.

The ownMinimum-1 fallback is stored separately in fixed group units. For an all-padding mV lane beside a hidden[-500,500]uV lane, group range1000 gives0.12px/uV and own baseline150-0.12=149.88, without multiplying that fallback by1000 or expanding the group. The new literal control is discriminating. Constant nonzero lanes are not misclassified flat because zero is included in extrema.

Visible lanes compact in header order with equal device heights. Baseline uses lane bottom and that lane's own fixed-unit minimum, unzoomed base scale and positive-up pan. Samples multiply factor/base/scale once. No per-lane clipping, hidden refit, shared-min baseline or DPR multiplication is added. Existing exact90/138 baseline, amplitude/pan, narrower hidden-fit and mV-first golds match the approved arithmetic.

## Time, path and caller-state combinations

X subtracts channel offset from view start before adding index/fs, preserving common2^53 offset selection. Window bounds include the immediately crossing neighbors via floor/ceil rather than dropping a line that crosses a viewport boundary. Original padding indexes reset connection state, so no line bridges an internalNaN. Full-resolution connected samples use actual lineTo, while gap resumption uses moveTo.

Additional source-only combination traced independently: fs1, offset4, view start4.5/span1, samples[-1,NaN,1] and width100. Relative offset is-0.5, bounds retain indices0 through2. The first point isM(-50,150), index1 breaks connectivity and index2 isM(150,30), never an interpolating line across the visible interval. This combines skew, both crossing neighbors and an internal padding gap, rather than inferring gap correctness from separate constructor tests. It is static reasoning, not an executed new control.

Draw establishes identity transform, opaque alpha/source-over, no filter/shadow/dash and explicit stroke settings, then restores caller drawing state in finally. Baseline remains2px, trace width defaults1 or supplied positive finite width. Preparation and repeat draws restore ambient font. Source uses scalar loops, prepared numeric fields and prepared emptyDash. No arrays/objects/closures/string concatenation/TextMetrics or allocating tuple/grid-return calls occur along the successful A2 draw path. Canvas implementation internals are explicitly outside this application-source claim, and no heap/RSS measurement is inferred. Refusal Error allocation remains allowed.

## Evidence and bounded inventory

Only waveform.ts/test.ts differ. Parser/readout/caliper consumers are unchanged. Original71 test bodies are retained, with only imports plus18 new A2 controls added. The author source-stable receipt reports89 units, scoped lint and core no-emit types passing. It separately reports12 selected immutable independent diagnostics: nine trace-placement plus three storage controls. The three actual grid-painting diagnostics were deliberately filtered, not passed or silently relabelled. All are author executions, not this reviewer's. Root had not independently replayed at assignment.

Actual amplitude/time grid-line painting and label/background-box painting are deferred toA3. Reusable grid scratch and measured labels do not establish those draws. AC18 decimation/threshold/order composition is deferred toB. No new public index/serving, routing, page, producer or worker integration is claimed. Actual canvas pixels, browser DPR/state and source-to-artifact/cross-target results remain separate. Comments and handoff accurately name this partial inventory.

Immutable SHA256 values:

- waveform.ts: `71e705d27525535a992468253c962833e20b82c774615bbd75ef3bacd37f7a62`.
- waveform.test.ts: `92965d30ac1c3f613abc459ad015ab6dd5cde381d5341d57e31c1f01e9b5ef49`.
