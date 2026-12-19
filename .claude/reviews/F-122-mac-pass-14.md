# F-122 solid surface compatibility review, pass 14

**Author / reviewer**: Codex coordinator / independent Codex reviewer.
**Result**: 0 defects, 0 smells, 0 nitpicks.

The equipped browser run found a regression in the existing opaque
surface camera. Pointer capture succeeded, but the strict surface worker
refused a ray-only Depth key. The focused reproduction recorded the
`UnknownOption` worker reply. The correction sends the five surface
camera fields and displays Depth in the ray mode that implements it.

The focused release-browser rerun on tier A passed the half turn, pan,
zoom, reset, resize and rollback checks. The existing test also asserts
that the solid surface has no Depth control.
