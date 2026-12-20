# F-124 independent review, pass 2

**Reviewed**: staged tree `df678d4091d4613957f166fd8c4e10d98121c1d9` against `04a07e07`.
**Reviewer**: Independent Codex reviewer.
**Result**: 1 defect, 1 smell, 0 nitpicks.

Switching modes while a temporal draw receipt waited could make the page
adopt the new residency and discard the facts from the frame that drew it.
A later mode refusal could then restore old facts. The warm retirement test
also needed to intercept the receipt from a staged source specifically,
so a cache hit could never satisfy the test.

The first pass's stage ownership, exact series release and source-buffer
reservation issues were repaired. The reviewer checked the source and fixtures.
