# F-277 measurement sequence design review, Codex pass 1

Date: 2026-11-16
Author: GLM through OpenCode
Reviewer: Codex root
Reviewed plan body SHA-256: eeccd2dda88c495194491d5e28793ba8e5d7ef3dd9b023899686195759f64363
Original approved prefix: 116657 bytes, SHA-256 ed3232c50b90028200be00c4404308f2b06bca3fcdf3da56f18cd1bda32255bd

## Counts and ruling

0 defects, 0 smells, 0 nitpicks in the bounded sequence amendment. Approve proposed steps1 to5. Omit optional step6 from the measured acquisition. The independent functional diagnosis already records the post-value410, so a second inspect is unnecessary in every measured case.

## Independent evidence

Root checked that the entire approved prefix remains byte-identical. The synthetic functional record contains two8by8 mono16 cases, stored-window and no-window, using the pinned release binary e442ce36. Both have file200, held inspect200, value200 with source decoded, then inspect410 with file-gone. Their file census moves0to1to0 while the decoded frame census moves0to0to1. Both owned servers have confirmed termination. This is functional evidence only, with no timing, RSS or HWM collector.

Root read take_encoded_if_ready and inspect_route in the worker source. Completed decoded frames remove the encoded file. The id-based inspect uses a kept reply or encoded bytes, so this classic single-frame flow cannot satisfy the old post-value inspect200 criterion. Inspecting before value observes the same parsed window fields while preserving the decode route and production retention policy. No numerical figure, memory budget, tolerance or acceptance threshold changes.

## Implementation and evidence boundaries

Implement only the runner case sequence, the corresponding case validity census and their existing test file. Extend the existing inert lifecycle harness with a behavior control that refuses inspect after value, so the actual measureCase order is exercised and reversing the two requests turns it red. Preserve the exact calculation and fixed constants. The new census must be checked from the observed record rather than assumed.

The native binary build checkpoint and the new instrument tree are separate identities. Preserve the old prebuild record and prove unchanged native source blobs when reusing its pinned binary. Do not rewrite historical build evidence to label that binary as newly built from the amended instrument tree.

This approves the sequence design only. The temporary coordinator still needs clean independent exception-path review. Stage and review the amended instrument before pinning its new identity. No measurement acquisition, optimization, accepted baseline or story completion is authorized by this report. All three invalid earlier attempts remain preserved.
