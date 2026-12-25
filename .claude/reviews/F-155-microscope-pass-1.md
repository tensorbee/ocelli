# F-155 review, pass 1

**Reviewed**: Working F-155 implementation on `9242b4f0`, before the Save and source-retirement fixes.
**Author / reviewer**: Codex primary and independent Codex reviewer `s70_review`.
**Result**: 2 defects, 0 smells, 0 nitpicks.

## Acceptance challenged

AC4 and AC5, including the private document lifecycle and operations
received after a source has been retired.

## Evidence

The reviewer traced source and document ownership through the Images
entry points. The earlier direct Chromium run covered ordinary two-window
editing. It did not cover Save and reopen or a file-change refusal.

## Defects

### D1, Save crossed the room boundary

Save composed its SR from private and shared marks. An operator could
save both, opt out, then save another private edit. The new SR would
supersede the first without the hidden mark. Scope Save, report attribution
and document dirty tracking to the private store. Exercise a download and
load while sharing is active.

### D2, Retired files admitted incoming marks

After file-change detection, the retired File remained in the series
index. Admission checked that index and the viewport mode but ignored
the file's retirement. Use the open and changed sets before replica
mutation, and deliver a held operation after retiring its frame.

## Verified clean

The direct Chromium run exercised opt-in, concurrent adds, text conflict
resolution, Undo and terminal removal. Those observations precede the
final fixes and require replay on the reviewed implementation.
