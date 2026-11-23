# F-265 draw controls final narrow preflight, pass3

Read-only prepared controls `/private/tmp/F265-root-draw-controls/diagnostic.test.ts`, SHA256 **a4cbec779f082051f096951f294c48d42f6283bc96cc5c7bb7b88a852fec2ccc**. Final canonical authority remains824d3be2. Fifteen controls are still unexecuted. No moving renderer source read, tests, probes, builds, browser, measurements, product edits or subagents by this reviewer.

**0 defects, 0 smaller issues, 0 nitpicks** in the repaired controls within this bounded preflight. S1 closes. D1/D2 closure from pass2 carries forward.

finitePoints walks aggregated white-stroke observations in order and removes only adjacent identical-x/y joints. It is used by all finite coordinate golds, including the narrower-lane and mV-first indexed assertions. A valid split stroke[P0,P1] followed by[P1,P2] therefore produces the same finite vertex gold[P0,P1,P2] as a single stroke. Distinct coordinates and order remain constrained, with no tolerance widening or change to literal placement/unit expectations.

The NaN subpath control deliberately retains its raw stroke point stream and exact[M,M] command assertion, without applying finite normalization. It therefore still rejects a line drawn across the padding gap. Width checks continue to require every white stroke width3 and nonempty trace output. There is no exact one-stroke-per-lane condition.

Actual WaveformRecordError/code and zero context operations before structural refusal remain checked. The opaque background records effective alpha/composite against planted alpha0.4/xor and caller restoration remains. Optional-output identity/reset, group-fit, own-min baseline and absolute time-grid phase literals are unchanged from pass1. This is readiness for selected recording-command controls, not exhaustive renderer correctness, actual canvas pixels, browser DPR, allocation measurement or feature acceptance. Root owns subsequent execution and source review.
