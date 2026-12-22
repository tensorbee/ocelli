# F-129 review, pass 4

**Reviewed**: staged tree `0b2a0758fd98def28cb774d4b5cbb5964273463a` against `d397be07b1af9c7a2ac7b3142d0f7d54de66a2d9` for the repair, with approved implementation base `51e87519ffd6fd18e5eef6c841554a724ddd9b24`
**Author and reviewer**: Codex sprint implementation, independently reviewed by the Codex agent assigned to F-129 review
**Result**: 0 defects, 0 smells, 0 nitpicks

## Acceptance challenged

AC1 and AC2 for the bounded numerical repair. I replayed the original
separate-versus-contracted affine overflow and the adjacent oblique
stencil overshoot. I challenged both against a valid neighbor near the
finite bound. I checked whether this repair touched the AC4 and AC6
publication code covered in the prior pass.

## Evidence

| Command or selected cases | Source and input | Evidence | Exit and observation |
|---------------------------|------------------|----------|----------------------|
| `git diff --check` against the approved implementation base | Pinned staged tree | Executed in this review | 0 |
| Python binary32 coefficient conversion and independent envelope replay | Pass 2 named U8 slope and intercept, pass 3 oblique constant U8, a finite adjacent oblique, ordinary wide U16 and width-one U16 | Executed in this review | 0. Both overflow cases refused. The pass 3 envelope exceeded the binary32 maximum by approximately 3.219 parts per million. The finite neighbor with the slope reduced by 10 parts per million remained eligible. Ordinary broad and narrow decisions were unchanged. |
| `git diff --exit-code` for `volume.rs`, `volume-worker.js` and `page.html` against pass 3 | Pinned staged tree | Executed in this review | 0. The implementation diff is confined to the finite-range check in `reslice.rs`. |

## Defects

The pass 3 oblique overflow finding is closed. The finite guard reserves
both the interpolation and rescale error before checking the device's
binary32 maximum. The earlier named overflow remains refused. Its
absolute modality envelope is approximately 75.53 times that maximum.

## Smells

None found in the reviewed scope.

## Nitpicks

None recorded.

## Verified clean

The finite adjacent oblique uses the same constant U8 source and window
width as the original adjacent witness. Reducing its slope by 10 parts
per million leaves a spare margin of approximately 6.756 parts per
million after the error envelope, so the guard still accepts it.
An ordinary U16 reslice with slope 1, intercept -1024 and width 400
continues to use the accelerated route when its other requirements hold.
The width-one high-gradient case continues to take the existing CPU
route. The guard is shared by initial preparation and window changes,
and provider publication code is unchanged from the third review.

## Limitations and handoff

This was a bounded repair review. The numeric replay exercises the
admission decision analytically. It does not claim to rerun the shader
or the release viewer. The implementation agent held the exclusive
physical GPU and browser. Exact-tree browser recovery and final sprint
verification require their own receipts.
