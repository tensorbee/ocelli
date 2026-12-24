# F-151 review, pass 4

**Reviewed tree**: `9b1847f13f1d5fb5a0444d7cdc39aab5f77e4f59`
**Author / reviewer**: Codex primary and independent Codex reviewer `f151_review`.

## Acceptance challenged

AC6, exact shipped Rust dependency closure and generated notices.

## Evidence

The revised regression checks all 166 locked crate and version entries.
The reviewer confirmed that replacing the SHA-256 provider with another
name at the same count fails the named-package assertion. All 106 tests
in the supplied licence gate passed.

## Defects

None.

## Smells

None.

## Nitpicks

None.

## Verified clean

The changes since pass 3 reconcile the expected closure without loosening
the full generated index comparison. The product and plan keep the clean
pass 2 review.

## Limitations and handoff

The reviewer inspected the pinned source and supplied results without
running a build. The complete staged feature profile and final-state
verification remain separate evidence.
