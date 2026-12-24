# F-136 review, pass 1

**Reviewed tree**: `776573bb1a8cfc462eb239fcc339900b3c7069b1`
**Author / reviewer**: Codex primary and independent Codex reviewer `f136_review`.

## Acceptance challenged

AC2 and AC6, selected local pixels and ownership across both windows.
AC3, actual geometry restored and managed windows after manual movement.

## Evidence

Reviewed permission handling, topology matching, opener handoff and native
page tokens. Reproduced the moved-window defect with a read-only in-memory
ScreenDetails and WindowProxy harness. The selection fallback and stale
pixel findings were established by source tracing.

## Defects

### D1, Missing selected frame silently falls back

When the child fails to open the selected file while peers open normally,
the popup-specific open picks the best series and its first frame. Refuse
the missing frame visibly and assert that no replacement frame paints.

### D2, Placement reports success after browser overrides

The restore checks only the destination screen. Same-screen clamping can
change the saved size or position. A managed popup moved to another
screen is also focused as if it still occupied its old target. Confirm
the actual geometry on restore and recheck the existing window before
focusing. Save a moved position in the regression.

### D3, Frame assertion admits stale paint

The browser checked a requested scrubber position and an opaque canvas.
An opaque prior frame can survive a pending request. Read a distinguishing
pixel on the synthetic canvas before asserting publication.

## Smells

None.

## Nitpicks

None.

## Limitations and handoff

The reviewer did not run browser or cargo commands. Re-run the focused
headless and physical checks after remediation and obtain another pass
against the staged replacement tree.
