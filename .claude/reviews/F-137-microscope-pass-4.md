# F-137 review, pass 4

**Reviewed tree**: `7df75a0d3a8b7dd85951691be00d4f99478a8119`
**Author / reviewer**: Codex primary and independent Codex reviewer `f137_review`.

## Acceptance challenged

AC2 and AC4, whether a newer peer draw survives an unchanged local repaint.

## Defects

1. A layout repaint replaces the ordinary draw controller. This invalidates
   a ready peer preview even when the local selection and window are the
   same. Fence the linked preview by local presentation identity and the
   actual room revision. Re-prepare when the preview key changes during
   a resize.

## Smells and nitpicks

None.

## Evidence and limitations

Read-only review confirmed hidden-cell retirement and stale repaint
deduplication. It found the separate adoption failure by tracing layout
repaint through the ordinary draw entry point. Repeat the browser test with
an incoming preview held across a layout switch.
