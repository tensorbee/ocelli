# F-265 shared helpers independent source review, pass2

Frozen full tree `91e17216dd30b93a282a85907f60a2dd67655766` over `0e9a36f8f8474a1f33738550cb85189221a01c2a` in `/private/tmp/ocelli-s48-f265-glm`. Read repository workflow, canonical Scope3/item8, previous source/control reviews, GLM repair handoff and immutable two-file delta. Domain guidance previously loaded remains applicable. No tests, probes, builds, browser, security checks or measurements executed by this reviewer.

**1 defect, 0 smaller issues, 0 nitpicks.** Original D1 closes. Original D2 remains on the adjacent adaptive initial-product overflow path. This is bounded helper review, not rendering, producer or whole-feature acceptance.

## D2 carried: adaptive starting pitch can still return Infinity

At waveform.ts540-542 the effective pxPerUnit is checked finite positive. The voltage branch correctly checks its final products individually. The adaptive branch at555 initializes minorPx as100 times pxPerUnit, but tests finiteness only inside the while(minorPx <8) body. If the starting multiplication already produces Infinity, the loop never runs and line564 returns Infinity as minorPx.

Concrete valid finite helper arguments: `paperGridPx(150,1000,"",1e308)`. Effective pxPerUnit is approximately1.2e307, finite positive. Its100-unit product overflows. Infinity is not less than8, so the result is `{minorPx:Infinity,majorPx:null}`. The same issue affects any non-uV group such as mm[Hg]. This violates both the prior final-pitch finding and the new documentation promising every returned pitch is finite. No execution or malformed record is needed for this source counterexample.

Minimum repair: reject/null a nonfinite starting adaptive pixel pitch before its loop, or finite-check the final adaptive minor as well, preserving the existing valid tiny-scale ladder and independent major disposition. Add a finite-large-scale adaptive control requiring null/null. Preserve the normal13 golds, Number.MIN_VALUE exact positive11.71875/58.59375 and the8px floor. Do not add an arbitrary amplitude or iteration cap. Correct the comment at553-554 claiming finite pxPerUnit guarantees a representable100-unit product.

## Closed and preserved behavior

Default span now computes `(latest-earliest)+samples/fs`, preventing common-large-offset cancellation. An exact2^53 one-second single-channel duration therefore yields1, while finite opposite offsets with unrepresentable aggregate span refuse waveform-skew before returning a drawable view. Its message is structural. The new tests first parse complete valid records, so a parser refusal cannot masquerade as the intended default-helper behavior.

Voltage100/500uV products now receive independent finite/floor checks. Adaptive pixel doubling removes the abstract unit-step overflow that the minimum-scale positive exposed. At120*2^-1074 effective scale, the initial minor12000*2^-1074 reaches11.71875 after1064 doublings, and major58.59375, both exact binary values. The remaining D2 concerns the opposite extreme before doubling begins. Time-grid code is untouched. Its0.04/0.2 products cannot overflow a finite positive pxPerSecond, so no analogous unhandled multiplication-by100 occurs there.

The complete parser prefix through WaveformView is byte-identical to the prior accepted helper input. Existing helper tests and normal golds are retained, with four new boundary tests added. No threshold, tolerance, grouping, calibration, sample-buffer ownership, public index or rendering path changes. Helper constants remain8px and1.25. Root's50 permanent units, lint/types and13 normal plus4 boundary controls were running at assignment. The existing four semantic REDs and author GREEN are distinct from earlier missing-export setup failures. Those four controls do not cover the newly identified adaptive starting-product overflow.

Final source SHA256: `41b8fc25a289efe4be1822daadac4fca580893c4f9bbbe57f43c7290ba1f8421`.
Final permanent-test SHA256: `47f0762f731d5c05338f4309f7387c4a47bcf020d359c5a131c368e3f67772dc`.

Readout assignment preflight is separate at `/private/tmp/F265-next-readout-preflight-note.md`. No implementation grant or feature completion follows this review.
