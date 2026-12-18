# F-311 review, pass 3

**Reviewed**: DeepSeek through OpenCode by Codex, staged worker tree
`839fbedb5f3145aaa3440c847c6cf6f9eda91f63` and application tree
`02f6672f1b74cd9351ff6dda7924c9db2ac44f1a`.
**Result**: 0 defects, 0 smells, 0 nitpicks

Checked the updated VA-API session ownership and retirement, plane
offset and pitch calculations and the visible frame comparison.
The Linux adapter distinguishes a bad packet on a live session from
a request after retirement. The raw duplicate close exercise depends
on the VA-API token model. The worker scoped it to Linux during review
to preserve the different VideoToolbox ownership contract. Ten-bit
non-admission does not imply successful portable playback.

The combined release binary had SHA-256
`13fd6903dbb4f5701f08330d31a8d62cf6ca22808495442989bee9872a1a7f29`.
I reran the three new focused cases. They passed, including all four
visible NV12 crop frames. Both supplemental codecs in both containers
played through the combined release. The original native scrubber still
returned 1. The diagnostic run recorded native AVC and named HEVC
refusals for both containers. The original open-GOP test returned 101.
No equipped acceptance or macOS regression result is claimed.
