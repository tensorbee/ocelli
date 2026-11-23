# F-241 shared requested-instance identity provider, pass 2

One fixture defect, zero smells, zero nitpicks at fulltree
`fdc8767a5d686f8656d64098328a2f57e9151d85` over1617e3b3.
Report: `/private/tmp/S48-F241-dicomweb-identity-fixture-review.md`.
Production validation remains byte-identical and policy-clean. The folder
fixture framing/order, native ordering, constructor setup and forwarding
helper smell are corrected. Root has not rerun this rejected fixture tree.

D1 remains in the new native builders. identity_data_set still delegates to
legacy part10_with_syntax, whose Meta SOP instance is2.25.1 while the positive
dataset SOP is2.25.30. The wrong-series-VR builder similarly uses dataset3
against Meta1. Use a scoped new-identity fixture constructor or override so
all these new valid-framing controls pair Meta/dataset SOP identity, retaining
only each intended fault. Preserve old general fixture behavior and production
parser/validator policy. Do not declare contradictory positive Part10 valid.

The omitted-SOP negative now meaningfully fails the wrong-member fixture for
wrongly accepting that mismatch, rather than only rejecting a valid retry.
Its production source restoration is exact and the same proof remains valid
through a fixture-only correction.

The author also disclosed an existing full-folder lib closure failure for
unregistered video/protocol files in serve.rs. It is an open F241 folder
integration obligation, not a UID fixture regression and not a waived gate.
No full-folder passing claim, video composer, runtime measurement, canonical
integration, ledger, commit or push follows this scoped review.
