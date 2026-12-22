# F-139, GSPS writer and export, review pass 1

Reviewed the developing change against base `712d5deb`. Codex implemented the
change. The independent review agent examined the Rust writer, native
viewer route, browser publication logic and test evidence without editing
the worktree.

## Findings

| ID | Severity | Finding | Resolution |
|----|----------|---------|------------|
| D1 | Defect | New output UIDs could collide with source UIDs used in other roles. | Refuse collisions across reference roles and private identifiers in the reserved DICOM root. |
| D2 | Defect | The writer accepted bare CR or LF in Graphic Annotation text. | Require CR LF for multiline text and exercise both encodings. |
| D3 | Defect | The manual invert toggle could produce 127 where a GSPS LUT reapplies as 128 to the same exact half-bin. | Compare both operations on actual stored samples before publishing an inverted export and name the refusal. |
| D4 | Defect | The provisional late-result test rotated the active image without replacing it. | Hold the route reply across a source replacement and show a successful export from the original source after reopening. |

The reviewer independently calculated the half-bin result. No browser or GPU
run was part of this review. The four fixes require a fresh independent pass.
