# F-327 review pass 1

**Date**: 2026-12-17
**Author / reviewer**: Codex release preparer and independent Codex release reviewer.
**Reviewed tree**: `4ece8885b8ff5cd2b8e7023347862f13e8cdd1ff`.
**Findings**: 1 defect, 0 smells, 0 nitpicks.

## Defects

The 0.1.1 release notes omitted the measured pixel divergence bound.
The notes need the bound and coverage of the 74 judged monochrome views,
with the unmeasured views and unsupported sources identified. Confirm the
reported coverage and bound on the final candidate.

## Verified clean

The version bump aligns the three npm manifests, their dependency links and
lockfiles, and all 16 Rust workspace members. The installed tarball
verifier derives its expected version from the WASM manifest. The focused
TypeScript suite passed 305 tests. Release-note syntax, backlog, sprint
plan, prose and staged whitespace checks passed.

## Limitations and handoff

The review checked package and notes preparation. Full equipped verification
and the publication checks remain part of release preflight.
