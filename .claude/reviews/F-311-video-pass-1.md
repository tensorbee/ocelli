# F-311 review, pass 1

**Reviewed**: DeepSeek through OpenCode by Codex, staged tree `b777ff1b491ba299f7ed7d962f139ee76e0e5482`.
**Result**: 1 defect, 0 smells, 0 nitpicks

D1. The ignored open-GOP test expects all Linux machines to refuse
the original 64 by 64 HEVC picture. That expectation belongs to the
particular driver. Restore the original frame 14 decode and independent
NV12 digest on every supported platform. Keep the physical limitation
visible on the current host.

Earlier implementation feedback addressed in this tree covered allocation
of the entire surface pool and readback image, the selected AVC PPS,
profile and entrypoint counts, and handle width. Checked the direct VLD
path, session retirement, request routing, optional SDK and plane copies.
The supplemental 192 by 192 checks are independent of the required four
cases. Neither the capability report nor playback at a different size can
satisfy AC2.
