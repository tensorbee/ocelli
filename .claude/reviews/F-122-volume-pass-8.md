# F-122 review, pass 8

Codex reviewed the DeepSeek camera changes at staged tree
`2b777d71e38b3aae6d43e68770fce80479b4aedc`.

**Result**: 0 defects, 0 smells, 0 nitpicks

Camera fitting now computes projected depth once from the original
double precision extents and the camera forward in the same coordinates.
The view box still uses the patient-space forward for translation.
The two projections agree for both the oblique and identity orientations.

The first candidate used narrowed spacing and missed the near plane
by about 0.00000022 mm. The revised implementation passed at the
original 0.8, 0.7 and 2.5 mm spacings with the 1e-9 tolerance intact.
The regression compares the interval against direction-column dot
products at five positions with nonzero pan, azimuth and elevation.

Both camera tests and all 141 tests across nine selected renderer suites
passed. The volume Wasm release passed the physical WebGPU and WebGL2
viewer runs. Reversal released four and one cells respectively.
