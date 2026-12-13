# F-307 implementation, review pass 3

Reviewer: Codex design_320, independent of the composition fix.
Target base `e5565e8fc5a411d29688438a760e3db61285727d`. Reviewed
StackViewport blob `40d646b58d9d78df444f3668b9235550e76e08a0` and adapter
blob `105b69c2887a45ae7c36c7b7a0708985f3e1d7f8`.

**Count: 0 defects, 0 smells, 0 nitpicks.**

A new-series request takes ownership of its reset policy before awaiting
clear or show. While it owns the reset, the display effect uses the new
series defaults and the current invert setting. Completion, failure and
cleanup release that request's reset only. A replaced request cannot clear
a newer request's reset. A remounted view starts with no reset owner.

Whitespace passed. This review establishes the source composition fix.
The browser timing and first-paint observations are recorded separately
in the trial evidence.
