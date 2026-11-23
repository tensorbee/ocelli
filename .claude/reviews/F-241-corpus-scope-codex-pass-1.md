# F-241 corpus scope independent review

Result: **0 defects, 0 smaller issues, 0 nitpicks**. The scoped clarification is approvable. This is a normative design review only, not approval of generated instances or corpus implementation.

Reviewed canonical `.claude/plans/F-241-design.md`, Git blob SHA `8c955cbd2bf891d15d40be3841329174c1b3b531`, file SHA256 `f8c44fec3a290565f8f3b2cf12a405fda1ea9f728d4a7d7cffcc3d3323e7b98e`, especially lines2081-2097 and the preceding eight-case matrix. Exact read-only snapshot: `/private/tmp/F241-corpus-scope-reviewed-plan.md`. Repository HEAD at review was `6134e92edc349885c0fbb1b648f5807e101b82a8`. Canonical DICOM expert and tooling skills were read. The reviewer authored neither this corpus amendment nor its implementation.

Current primary DICOM pages were fetched during this review. All relevant page headers identify **2026d**.

- Under the selected Video Photographic Image IOD, Modality must be XC. This validates the amendment's correction without implying every video transfer syntax mandates that particular SOP choice. [PS3.3 A.32.7.4.1](https://dicom.nema.org/medical/dicom/current/output/chtml/part03/sect_A.32.7.4.html)
- The Video Photographic module table makes VL Image mandatory. Its specific VL depth enumeration is Bits Allocated8, Bits Stored8 and High Bit7. The IOD encoding-constraint subsection contains no alternate depth exception. [PS3.3 A.32.7.3](https://dicom.nema.org/medical/dicom/current/output/chtml/part03/sect_A.32.7.3.html), [C.8.12.1.1.2](https://dicom.nema.org/medical/dicom/current/output/chtml/part03/sect_C.8.12.html), [A.32.7.4.2](https://dicom.nema.org/medical/dicom/current/output/chtml/part03/sect_A.32.7.4.2.html)
- HEVC Main10 requires Bits Allocated16, Bits Stored10, High Bit9, unsigned samples, Samples per Pixel3, Planar Configuration0 and YBR_PARTIAL_420. MP4 and MPEG-TS are permitted containers. Its transfer syntax is `1.2.840.10008.1.2.4.108`. Relabelling these fixtures as8bit would violate this explicit descriptor. [PS3.5 8.2.11](https://dicom.nema.org/medical/dicom/current/output/chtml/part05/sect_8.2.11.html), [A.4.10](https://dicom.nema.org/medical/dicom/current/output/chtml/part05/sect_A.4.10.html)

The side-by-side depth discrepancy is observable from those texts. Treating `iod-depth-conflict` as a local named evidence limitation is a justified conservative inference. It is not a claim that the DICOM committee has adjudicated an erratum or that no other SOP can exist. The amendment makes neither claim.

The boundary is explicit: eight codec/container stream cases, of which exactly two are Main10, require actual parsed SOP/modality/descriptor comparisons and `validationScope: stream-transfer-syntax`. Both Main10 cases and their manifest/audit facts must carry the named discrepancy. The text disclaims eight full-IOD passes, retains actual10bit gold, and forbids silently manufacturing an alternative SOP or changing depth to obtain a pass. It also preserves pending reference attempts and separates host extraction/decode evidence from Ocelli runtime/browser/oracle evidence. Therefore a passing stream audit cannot be mistaken for full-IOD conformance under this amendment.

No product or canonical document was edited. No Cargo, browser, GPU, corpus execution or measurement was performed.
