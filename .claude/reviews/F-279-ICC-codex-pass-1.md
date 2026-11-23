# F-279 ICC independent review, pass1

Verdict: 2 defects, 1 smell, 0 nitpicks in this bounded frozen slice. No whole-feature approval.

Input is full tree `cb6953e265a12688be70a0987ebfdc0e632a81c8` against `1bfe7c3aefdf3f296ec77d4f3d4d143f4791f06c`. Exactly four paths change: dicom frame_open.rs/lib.rs, pixel color.rs and folder-viewer colour.rs. Reviewed their complete changed production functions and new test modules with the existing metadata projection, ICC attachment and palette scaling contracts. The four blobs are respectively `97248016bb0864710e1126d63ed9fbc6da601f35`, `b59399884413de26b85b2ef487eb99fdace53c79`, `3eb915b68b792b5d6fb1d0745277d400556c9e7b` and `2575261ce564bb0b174e7fb3811f2187a4cbfe72`. Each is byte-identical in root's composed tree `cb51da3812386dafe8315bef2fd9d8a5a7cfe8fb`, so its targeted receipt applies to these files. Root's other Session/fixture delta is excluded here.

## Findings

D1. New profile-status tests do not compile. Folder-viewer colour.rs lines152 and192 construct PrimitiveValue::U8 and PrimitiveValue::Tags with Vec payloads, but the pinned API requires SmallVec. Root's actual composed preflight has two E0308 diagnostics for exactly these sites and own101. Convert the inputs with the existing API's Into conversion. The five status tests have no runtime pass in this frozen state. This is one fixture compilation defect with two sites, not two behavioral failures.

D2. Palette depths are recomputed in both resolve and with_icc. The approved Approach5/AC6 requires the palette depth calculation once per frame in with_icc and reading the cached value per pixel. Added resolve code derives palette_icc_depths, then with_icc derives it again before overwriting the field. This violates the explicit structural contract even though computed values are coherent and output is unchanged. Initialize an unused default in resolve, compute actual depths when ICC attaches, and retain the cached read in pixel. No measurement or observable speed claim is attached to this source finding.

S1. The synthetic identity_profile constructor claims a version4.4 header but never writes bytes8..12, leaving them zero. Correct those four bytes to the declared version or accurately describe a deliberately parser-minimal nonconforming header. The test currently exercises the parser's tolerated subset and does not prove the constructed object has its advertised header. This does not invalidate the independent expected palette depths, which are checked without applying this profile.

Pending root repairs were not considered part of this frozen verdict.

## Verified behavior and test scope

The new public accessor returns a borrowed reference from the existing top-level tag lookup, with no copy, re-encoding or nested-profile search. The export is reachable and older accessors remain intact for their existing callers. read_profile performs exactly one accessor call, distinguishes absent from all present non-byte projections, and passes the borrowed byte slice to the existing ICC parser. Its complete parser-error-to-status mapping remains unchanged. A malformed/empty element still means present and not applied under D30. Text and Tags builders exercise the intended MetadataValue projections once their compilation is repaired. The synthetic committed gamma fixture has explicit provenance and is reused rather than generated from candidate output.

The cached field is private and only read in the palette branch when ICC is Some. That option is assigned only by with_icc, which derives depths from the same immutable owned palette. The palette cannot later be replaced through the public builder methods. with_sample_scale rejects palettes, and with_icc's video early return is unchanged. Therefore the duplicate computation is unnecessary work and a plan mismatch, not stale-cache output corruption. Non-palette RGB and YBR pixel application paths are unchanged. No wrapper, unsafe, tolerance or parser/gate relaxation was added.

The R1 expectations are independently consistent: declared16 entries above255 retain scale shift8, yielding depths16. Declared8 entries use shift0, yielding8. A declared16 palette whose entries all fit8 activates the established fallback, keeping shift0 and depths8. The three tests assert the private cached values after attachment. Existing behavioral palette ICC fixtures remain unchanged. These assertions can test cached values, but cannot prove computation frequency. That requirement must be reviewed in source.

The identity-profile payload table has six sorted signatures, count6, first payload offset204 and aligned 12/20-byte curve/XYZ payloads, total300 bytes. Each curve has count0, and the XYZ columns use literal s15Fixed16 identity values. No expected ICC output is inferred from that identity matrix, which the tests never apply. The absent version write is the specific documentary/input defect above. Full ICC-file conformance is not asserted from the accepted parser subset.

## Evidence and limits

Inspected `/private/tmp/F279-root-ICC-composed-preflight/results.json` and profile-status.log. The profile target records compilation failure101. The pixel color test target records own0, covering its existing rows and new cached-depth cases. These are root executions, not reviewer executions. Tests-before-production missing-field compilation is scaffold evidence only, not a semantic negative control. Applied ICC and palette region-route fixtures remain a separate root-authored review input. No whole F279 completion, benchmark improvement or upstream acceptance follows from this slice.

No native/Cargo/rustc, browser, security/guard, encoding, memory or performance acquisition was executed by this reviewer. No tracked files, index or canonical records were edited. Review used immutable Git source and root receipts only.
