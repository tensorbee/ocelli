# F-311 review, pass 2

**Reviewed**: DeepSeek through OpenCode by Codex, staged tree `74ebff485e3f741336e69cb9446180129fa6d46c`.
**Result**: 0 defects, 0 smells, 0 nitpicks

D1 closed. The only change from pass 1 restores the open-GOP assertion
independent of platform. The test fails with PlatformOutput here. This
is a code review result. Equipped acceptance remains blocked.

The release viewer registered and primed the direct VA-API backend on
the Quadro P400. Chrome 159.0.8154.112 displayed native AVC in MP4 and TS.
The strict four-case scrubber returned 1. The two original 64 by 64 HEVC
inputs receive named host refusals. The open-GOP case returned 101 in the
focused hardware test. Recheck all three on a capable Linux device.

Separately, the product matched independent FFmpeg NV12 hashes on 240
synthetic frames with repeat seeks. I exercised all four 192 by 192
supplemental streams through the release viewer. These runs leave AC2 open.
