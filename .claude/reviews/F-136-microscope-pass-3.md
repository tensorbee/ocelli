# F-136 review, pass 3

**Reviewed tree**: `0dde9a70dc343392f840e479089c694aa3365b70`
**Author / reviewer**: Codex primary and independent Codex reviewer `f136_review`.

## Acceptance challenged

AC3, restoring an open window whose position changed and reusing or saving
a detached window that navigated to help.

## Evidence

An in-memory run against pinned source confirmed the actionable refusal
when the open window's current bounds differ from the saved rectangle.
It reproduced reuse and save after navigation to the More page.

## Defects

### D1, Help page is treated as an Images window

Origin equality lets Open focus a popup displaying More or Use and lets
Save include that popup. Require live Images ownership before either action.

### D2, Usage guide overstates open behavior

An already open window at its saved placement is focused with its local
selection. Qualify the description of a newly opened window.

## Smells

None.

## Nitpicks

None.

## Limitations and handoff

The reviewer did not launch browser or build commands. Re-run the virtual
navigation regression and the physical placement and restore checks.
