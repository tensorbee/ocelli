# F-156 review, pass 1

**Reviewed**: Working F-156 implementation on `cfe17b90`, before the presence lifecycle repairs.
**Author / reviewer**: Codex primary and independent Codex reviewer `s70_review`.
**Result**: 5 defects, 0 smells, 0 nitpicks.

## Defects

1. A packet received after a peer's expiry deadline but before the next
   sweep could update its old peer record without a fresh challenge.
2. An invalid native scalar window could advance the presence sequence
   and enter Follow. In particular, LINEAR width below one and values
   outside finite binary32 were admitted by the browser parser.
3. Ending Follow could leave the local viewer at the followed frame
   indefinitely even after the presentation replica had accepted a
   different room frame.
4. Cursor clearing scheduled on animation frame could pause behind
   a hidden tab. A new frame could also be published with the old cursor.
5. The browser geometry observation was only made before zooming the
   recipient. The test did not constrain cursor reprojection on relayout.

## Evidence

The reviewer traced the live channel, native window domain and painting
entry points. A controlled adapter simulation on the repaired working
code confirmed that the late snapshot prompts a fresh challenge and
invalid LINEAR width does not enter the roster. Browser tests need to
observe the refused preview, local camera, late cursor, and room rejoin
through the actual three-window route.

## Limitations

This pass reports the defects before repair. It does not clear the
working tree for completion.
