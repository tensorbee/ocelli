# F265 remote pan pixel poll source preflight, pass 4

Result: **0 defects, 0 smells, 0 nitpicks.**

Reviewed outside draft `/private/tmp/F265-remote-controls-pan-poll-draft.mjs`, SHA-256 `2335f1868fc4b86e7f48a31664ee2eb108b238505ffb354e438046cd9bfd55db`. Compared with prior reviewed grid-corrected draft `2a0fe6cf6434e73b608b2bec317305c0d7e93c9504227dfab054e008aa1022c4`. Aside from the explicit structuredClone lint global, the sole addition is the pixel wait before the unchanged final pan assertion.

The existing matching draw-ACK and exact desired-view wait remains first. The added bounded wait reads real placeholder pixels from the attached visible current source canvas, checks render/decode generations and intent against the initial READY, and refuses a failed owner. It requires all three original trace bands shifted by20*dpr using the same .6-lane arithmetic, five-row strip and accepted anti-alias colour classifier as the final strict assertion. Original rows cannot satisfy these displaced bands. No owner.view surrogate, sleep, tolerance change, omitted assertion or alternate gold is introduced. The normal finite harness timeout remains in force.

The final strict pan assertion and all other source, fixture and numerical contracts remain unchanged. This implements the external-sink observation correction approved in the separate pan observation report. A passing actual rerun is still required. A timeout must remain an unresolved failure rather than justify a relaxed predicate.

No runtime/tests, native/browser/build/GLM execution, product/index edits, measurements or nested agents. This source preflight approves the bounded wait, not a claim of actual eventual rendering success.
