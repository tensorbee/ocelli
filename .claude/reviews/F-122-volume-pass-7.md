# F-122 review, pass 7

Codex and an independent DeepSeek review lane examined staged tree
`6f7cb0a2eaa04f9ddfa8f77cb11e135dda263283`.

**Result**: 1 defect, 0 smells, 0 nitpicks

D1. The depth calculation pairs patient-space forward components with
volume-axis extents. Consider a 90 degree rotation about Y with the
default forward along volume Z. The code projects the X extent where
it needs Z. Unequal X and Z extents therefore change depth coverage
under rigid rotation. Project in volume coordinates and test both
ends of the slider against an independently calculated interval.
