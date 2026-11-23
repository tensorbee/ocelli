# F-241 negative browser fixture source review

Result: **0 defects, 0 smaller issues, 0 nitpicks** for the narrow reproducible generator. This does not approve browser/runtime observations.

Reviewed root-authored `scripts/video_browser_fixtures.py`, Git blob SHA `5313157c4b0ca516730656083345c55f3e69455f`, SHA256 `1c563d8bc96e22f2628d791bb3fb888f535e7e56161240027686bc0e981b18cc`, plus its shared `write_video_instance` callee and the existing native matrix HTTP control. The reviewer authored none of these corpus/fixture components.

The script uses the existing small h264_colr.mp4 synthetic source with one nclx record. The record contains three big-endian16-bit colour fields followed by range flags. Only its matrix field at nclx+8..+10 changes, to9 or65535. Compressed pictures, timing, other colour fields and container sizes remain unchanged. The shared writer supplies the existing .102 Video Photographic/XC, three-component YBR_PARTIAL_420, unsigned8/8/7 and one-fragment empty-BOT envelope. No encoder, decoder, new transfer syntax, gold or manifest row is introduced.

The current source hash is `a94a1daf30ee1f6ae99d6a355b087d5e30c303fb7e4b6fb4a963ee67e68579ca`. A read-only byte/digest control confirmed both output Part10 hashes match fixtures.json, each independently reconstructed two-byte-patched stream matches its recorded hash, and that exact patched stream occurs in the corresponding Part10 bytes. This was byte inspection, not Python DICOM parsing. The existing actual native demux/HTTP control independently selects these matrix values from this source, accepts1/2/5/6 and requires400 video-colour with the exact numeric header/body for9/65535.

The evidence manifest names generator/source/output digests and explicitly limits scope to negative browser refusals. The source comment's four pictures,64by64 and25fps are consistent with the coordinator's separately reported ffprobe observation, not independently acquired here. The later harness must observe real native numeric refusal and the visible sentence rather than synthesizing an HTTP error.

No generator, Cargo, ffmpeg/ffprobe, browser, GPU or measurement was run. No canonical/product source was edited.
