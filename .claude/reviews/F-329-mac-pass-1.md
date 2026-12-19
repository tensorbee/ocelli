# F-329 integrated review, pass 1

**Reviewed**: staged tree `f6cd65d090f5ac79a7e40da0920b8891638080eb`.
**Author / reviewer**: Codex coordinator / independent Codex reviewer.
**Result**: 0 defects, 1 smell, 0 nitpicks.

The CI advisory gate exercises the collector's offline controls. The
documented full audit did not have a recurring invocation in the release
preflight. Add the full audit to that existing step and retain evidence
of any report findings. The candidate tarballs and audit require a receipt
from the canonical staged tree in addition to the isolated results.
