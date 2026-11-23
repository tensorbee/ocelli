# F-241 shared requested-instance identity provider, pass 1

One fixture defect, one smell, zero nitpicks at fulltree
`1617e3b380dd22ae18110d1a87df6310c9296931` over129e98e6. Production policy
is clean in both independent reviews. Reports:
`/private/tmp/S48-F241-dicomweb-identity-policy-review.md` and
`/private/tmp/S48-F241-dicomweb-identity-evidence-review.md`.
Root has inspected source and fixture framing, not rerun this rejected tree.

D1. Positive fixture admission is not sufficiently controlled. New folder
identity_part10 writes MediaStorageSOPInstanceUID2.25.3 plus NUL, a7-byte
value, relying on lenient File Meta parsing. Its dataset tags and the new
native identity builders also put0008,0018 after0020 tags. Correct framing,
ascending tag order and the positive Meta/dataset identity pairing, retaining
only the deliberate UID fault in each negative. Native tests must fail rather
than silently return when a known-valid expected-identity constructor fails.
The Explicit VR LE fixture citation is PS3.5 A.2, not A.4. These are fixture
corrections, not permission to tighten the shared parser or folder policy.

PS3.5 [7.1](https://dicom.nema.org/medical/dicom/current/output/chtml/part05/chapter_7.html)
requires increasing element tags and even value lengths.
[A.2](https://dicom.nema.org/medical/dicom/current/output/chtml/part05/sect_A.2.html)
specifies Explicit VR Little Endian. Source encoding was checked against
2026d, without patient payloads or copyleft source.

S1. The new native-test identity_element function only forwards to the existing
explicit_element with identical arguments. Delete this extra place to look
and call the actual existing fixture helper directly.

The source extraction retains UI/VM/one-NUL/syntax rules, request-validation
precedence, static errors, raw-body hash and receipt values. Folder serve
imports keep resolving through a re-export. No new video/MIME consumer is
claimed. The earlier mutation rejected a valid retry. It is a real semantic
failure, but does not prove the omitted-SOP-check direction. Use a focused
missing-SOP comparison negative during the fixture repair and restore source
exactly before final checks.

No native video, HTTP integration, source policy relaxation, measurement,
canonical product integration, ledger, commit or push is approved here.
