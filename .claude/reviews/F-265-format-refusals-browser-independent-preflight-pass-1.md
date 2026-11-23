# F265 format refusal browser preflight

**0D / 0S / 1N.** Ready for a bounded ordinary functional run. This is static preflight only, not browser acceptance.

Reviewed frozen full tree `be8201bad5bbf1907c0e9276f3447173d380f652` over `30f48b23cf66b35456f01c1b796f5c0822a8ae2f`, sole new `examples/folder-viewer/tests/browser/waveform-refusals.mjs`. Git blob `ce3e983665e8a65591873d023e60b1d2b84218d4`, SHA256 `44f216e5547031b14470c02d1ea32c23780b8461e54729c9b1685fcc526fdbb0`. Inspected immutable source and relevant native reader/page refusal paths. No execution, acquisition, source/index edits or delegated work.

## Verified controls

- Three channels * 501 samples * 2 bytes is 3006. The -2 and +2 fixtures have even OW payloads of 3004 and 3008, so their intended failures are actual sample-length mismatch rather than odd element framing. They target `waveform-truncated` and `waveform-extra` independently.
- Explicit zero and two Waveform Sequence items target the native exact-one-group check before selection of any group. No malformed item framing is required.
- Both Channel Time Skew and Sample Skew are present as valid DS zero values. Presence of both is the refusal condition even when both numbers are zero.
- Respiratory .9.6.1 and General32 .9.1.4 are discovery classes outside the admitted display set. The native class check precedes sample interpretation, so the intended `waveform-class` outcomes are not masked by their ordinary SS16 payloads. The separate SS32 allocated/stored form on an admitted class targets `waveform-interpretation`, before sample-length checking. It must not be described as a valid supported General32 encoding.
- The ordinary valid fixture has coherent Meta/dataset SOP/instance identities, counts, finite calibration and coded UCUM mV. Its 0/500/1000 plateau under .001 sensitivity is 0/.5/1mV, placing the middle plateau at .6 lane height under the approved fit.
- The page's discovery path offers these waveform rows without reading the waveform record. File IDs are read from the actual held file objects. Every malformed selection requires exactly one fresh `/waveform` request for that file's actual ID and one matching native HTTP400/error-code response. A prior startup refusal does not satisfy the slice after `before`.
- The fault predicate checks selected filename, no pending request, no retained signal, signalDisplayed false, exact named visible fault and hidden old stage/frame. It therefore rejects silently retaining a valid record or displaying group0 as successful output.
- Valid recovery before and after each refusal requires the actual valid source, no fault/request/RAF and three independently located white trace strips. This is substantive rendering recovery, not merely HTTP200 or state mutation. Cleanup remains in nested finally blocks.

## N1. Positive admission scope is Ambulatory ECG, not General ECG

The builder's default SOP is .9.1.2, Ambulatory ECG, not .9.1.1 General ECG. The malformed and recovery controls remain valid and useful. Do not claim this positive closes AC1's specifically named General ECG example. If that exact additional claim is intended, use the admitted General ECG class for the recovery fixture and preserve the numerical golds. Otherwise label the receipt accurately.

## Limits

The coordinator's static node/ESLint success and independent fixture validation are attributed evidence, not my execution. The browser does not cover skewed successful readout, label fallbacks/status/raw grid, padding gaps or the full native refusal matrix. These remain separate accepted inventory items. No full F265 or gate acceptance is implied.
