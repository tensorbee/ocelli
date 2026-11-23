# F265 shared waveform preflight independent review, pass 1

Result: **0 defects, 0 smells, 0 nitpicks. Source approved for this bounded component.**

Reviewed immutable tree `79d0593ba75970f32e4b8729c7ef5f4647f41e27` against `6ccd72e8179a80ddaf31e0a425b0b7202f9dd333`. Exactly four paths differ: `packages/core/src/waveform.ts`, `waveform.test.ts`, `index.ts` and `index.test.ts`. Waveform source SHA-256 is `dd7d519a90d31f33864fe58417b795462ed7b07602e2eda73f78c395b9126514`. Read the author handoff and frozen check, mutation and preservation receipts under `/private/tmp/F265-preflight-checks/`.

## Source findings

The complete original pre-context geometry body is moved into public `preflightWaveform`, including structural preparation identity checks, scalar validation, all-visible-lane affine bounds, sample/window bounds, decimation decisions and time/amplitude grid planning. Draw calls that same function before any context operation. Independently compared immutable source strings: the original geometry block and entire original context paint body are byte-identical. Existing waveform test bodies remain an exact prefix after removing the two added imports. No copied geometry formula, second geometry loop or changed old gold was found.

The no-touch boundary is concrete: preflight only obtains the WeakMap preparation and updates its existing lane/grid scratch and six captured paint fields. It invokes no context method and writes no context property. Missing/mismatched preparation still throws before context access, while numeric admission failures return false. A standalone successful preflight is not a reservation or durable publication token. Every later draw replans for its actual view and extent, including after a prior refusal or different successful extent.

The six captured fields are allocated with preparation. Successful drawing adds no per-draw sample copy, text measurement, application object creation or sample-proportional preparation. The retained visibility reference matches the original body rather than adding an array copy. Draw captures its exact preparation before synchronous admission and reads captured paint scalars afterward. If a caller view getter installs a replacement preparation, admission and paint still use the original reference selected before that getter, and the next call independently replans the replacement. The non-null assertion follows successful shared structural admission rather than substituting a fallback preparation.

The public barrel adds only `preflightWaveform` on the existing waveform leaf. The exact inventory repair names twelve literal approved waveform exports, eleven already exported in the base plus the new preflight. It is not derived from the implementation's keys. All unrelated inventory entries and assertions are unchanged. The baseline inventory failure and its separate old-index reproduction are explicitly retained, not relabeled as a passing prior suite.

## Controls and evidence limits

New controls inspect both context calls and property writes through the existing Proxy, verify no remeasurement, preserve the literal trace, reject structural mismatches, exercise derived overflow despite finite inputs, retry after altered planning, preserve all-hidden admission, and discriminate scalar recapture and synchronous preparation replacement. The retained mutation receipts identify three intended semantic failures with an exact source restore. Author receipts report 117 waveform tests, 1189 Core tests, scoped lint, all workspace types and diff checks passing. These are attributed executions, not reviewer reruns.

This review used immutable source reads, diffs and string comparisons only. No product/index changes, tests, builds, native/browser/GLM execution, measurements or nested agents. No native extent, page/worker protocol or resize implementation is present in this slice. AC28 and future resize admission/storage/commit ordering remain open. Clean source approval here does not certify those later consumers or the whole F265 feature.
