# F-276, independent review pass 2

Reviewer Codex sprint lead. Implementation author Codex volume worker.
Reviewed the worker diff from design base `70d7f460`.

The integer bound check now admits either zero sign. The source variant
distinguishes declared DICOM metadata from raw samples. Both generated-level
entry points validate the level-zero byte range and refuse before exposing
a partial level. Every accepted sample contributes its exact overlap
weight and the same weight to the denominator. The original DICOM padding
comparison is shared with auto-window.

The late-refusal control stages a first generated level under compatible
pairs, refuses the second level where the transforms differ, and observes
the prior brick through the normal public cut path before a valid retry.
The reserved-code control yields a valid derived integer zero when the
parent declared zero as padding and reads it back unchanged. Fixture receipts also
show old-source and controlled-mutant RED for the weighted padding case.

Zero defects, zero smells, zero nitpicks. Integration and feature-profile
verification remain separate.
