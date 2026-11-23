# F-270 coefficient-domain amendment review, pass 1

Reviewed 2026-11-15. Plan-only review, not implementation approval.

Reviewed `/private/tmp/ocelli-s48-f270/.claude/plans/F-270-design.md`, SHA-256 `7172e4be3c1e42d13af9149cb554c9203292f21d0a1af1fcbf8415f7c9aa303f`, specifically the appended Coordinator coefficient-domain amendment. Earlier source identity and the inherited panic remain recorded in the independent decoder checkpoint report.

**0 defects, 0 smells, 0 nitpicks. Approvable as a bounded design amendment.**

For a positive-pass block with P at most 31, the highest magnitude shift is P-1 at most 30. The union of all magnitude bits is at most `2^31-1`. Conversion to `i32` and its positive or negative sign application are representable, including negative `i32::MAX`. P=32 cannot guarantee that result for arbitrary decoded bits, even though its individual `u32` shifts need not overflow. P above 32 also makes a shift unsafe. Thus the conservative shared P<=31 boundary is justified by the current EBCOT magnitude and signed output representation, rather than by the SIZ stored precision. The exact extreme values are appropriate direct encoder/decoder controls.

The zero-pass all-zero exception is sound because it requires neither coefficient shifts nor a nonzero signed conversion. The amendment asks for the check before affected operations and does not require rejecting that exception. It correctly distinguishes legal header field encodings from complete-stream validity and from a decoder capability limit. The adapter control requires an actual returned error, sentinel preservation and a successful subsequent valid decode. A caught panic cannot satisfy it. Debug and release coverage, a real removal mutation, provenance updates and named LLD capability accounting make the proposed repair reviewable without arithmetic widening or a comparison tolerance change.

The proof is local to EBCOT coefficient storage and sign conversion. It does not prove that arbitrary extreme coefficients survive every later inverse wavelet or colour arithmetic operation. The amendment does not claim such a proof. Final implementation review must preserve that local meaning and inspect the check placement, all positive-pass entry paths and zero-pass shortcut. Existing later-transform bounds remain a separate concern if an actual trigger is established.

No implementation code was changed or tested by this plan-only confirmation. No whole-feature approval, malformed-input completeness claim, or resolution of checkpoint S1 is supplied.
