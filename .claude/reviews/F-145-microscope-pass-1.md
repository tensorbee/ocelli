# F-145 review, pass 1

**Reviewed**: Staged tree `4c71c8e38023644774bcc50850082d3f5f65d408`.
**Author and reviewer**: Codex primary and independent Codex reviewer
`s70_review`.
**Result**: 4 defects, 2 smells, 0 nitpicks.

1. Matrix profiles applied without validating the rendering intent.
2. The tag directory admitted in-header, unaligned, duplicate and
   partially overlapping entries.
3. Raw BulkData responses with an explicit supported transfer syntax were refused.
4. The whole-slide route admitted display-class profiles where DICOM calls for
   input-device profiles.
5. The current ICC documentation contradicted the new lookup behavior.
6. The independent reference lacked asymmetric Lab, modern stage-order and
   intent-precedence cases.

The parser now refuses unsupported rendering intents and malformed
directories. Raw bulk acquisition accepts the supported explicit native
transfer syntax. Whole-slide admission requires input-device class. Stack
admission retains the F-240 display-class route. The updated documentation
describes the supported transforms and the new Little CMS comparison covers
legacy asymmetric Lab and the distinct modern A2B0 and A2B1 transforms.
