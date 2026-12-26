# F-157 review, pass 2

**Reviewed**: Staged tree `d4fd8a1b1370de32513d699a7432c2592fd27d26`
against approved design commit `2a977a0d`.
**Author and reviewer**: Codex primary and independent Codex reviewer
`s70_review`.
**Result**: 4 defects, 0 smells, 0 nitpicks.

## Defects

1. The browser join helper shadowed the filesystem path helper. The
   renamed-source portion started an unexpected second viewer action
   and passed a promise to the sidecar write.
2. An exchange response could dispatch to an annotation port that was
   closed and reopened while that response was in flight.
3. Closing presence discarded its outgoing leave packet. Remote viewers
   could keep drawing the departed participant and following them until
   the presence timeout.
4. Canonical series identity still depended on locally observed
   frame-specific windows. Byte-identical files with different cached
   frame details could disagree on the series identity.

## Evidence and limitations

The reviewer traced the staged service and browser composition. The
primary reproduced the browser failure in Chromium and fixed the helper
name. The review identified the subscription and frame-detail interleavings
by inspecting the staged code. The review did not start a concurrent
browser or GPU run.
