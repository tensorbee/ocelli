# F-144 review, pass 1

**Reviewed**: Working feature diff against design commit `c4814e55`.
**Author and reviewer**: Codex primary and independent Codex reviewer
`s70_review`.
**Result**: 6 defects, 1 smell, 0 nitpicks.

## Findings

1. A failed tile could keep the old camera on screen and suppress valid adjacent tiles.
2. The initial backing-store sizing did not cap the canvas area.
3. Exact frame matching rejected relative Content-Location references.
4. Overlapping sparse tiles could paint in response arrival order.
5. A focal tolerance could merge two distinct explicit sparse planes.
6. The optical path name is only local to one SOP's Optical Path Sequence.
7. The tests had not shown a malformed response leaving an already cached frame intact.

The remediations bound both canvas axes and area, publish the most recent
settled plan including its gaps, and apply a deterministic plan order.
Frame locations resolve against the requested resource. Explicit focal
planes remain distinct and cross-SOP paths require compatible declarations.
The native and Chromium tests exercise rejection and cache retention.
