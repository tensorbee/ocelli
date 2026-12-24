# F-136 review, pass 4

**Reviewed tree**: `e41931dcb162e762b2265f59f78d3f3109dfcf66`
**Author / reviewer**: Codex primary and independent Codex reviewer `f136_review`.

## Acceptance challenged

AC3 with an open moved viewer and a detached window that navigates to help.
AC4 and AC6 through the retained topology and detached reader lifecycle.

## Evidence

The reviewer replayed the ownership and placement cases against the pinned
module in memory. A moved Images window prompted the user to close it
before restoring. After navigation to Use, Save preserved the previous
layout and Restore opened a replacement Images window. Use describes the
initial selection of a newly opened window.

## Defects

None.

## Smells

None.

## Nitpicks

None.

## Verified clean

The candidate checks current Images ownership before saving or reusing a
popup, restores a confirmed rectangle, and preserves the last saved layout
when no live Images windows qualify. The virtual and physical Chrome
acceptance runs passed.

## Limitations and handoff

The reviewer did not launch a browser or build. Feature profile verification
and its repeat on the completion metadata tree are separate from this review.
