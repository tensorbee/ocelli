# F-241 converted query design, pass 1

Draft not ready. Three defects, zero smells, zero nitpicks at plan SHA256
`a782fa99f0d9d62b068a85c2da5c4aac60d165d8748b7b7455d39e3971384113`.
Independent report by review_f279 is
`/private/tmp/S48-F241-readout-design-review-1.md`. Only the final converted
queries proposal is reviewed, not current GLM implementation or its private
approved library plan. No query implementation is authorized.

D1: packed pairs under64KiB do not account for the required native
4000-element Pt<Index> polygon, whose payload is96,000 bytes. Name that
fallible allocation, input/mask/result coexistence, their operation owner
and shared temporary admission policy without raising cache allowances.
Require maximum-size/refusal/release controls and retain the distinction
between payload bounds and deferred measured memory acceptance.

D2: nonnegative integers include2^32, which cannot fit the specified u32
point fields. Require local representation validation before intent ordering,
so a bad point cannot truncate or retire an earlier valid query. Native
image bounds remain a separate authority.

D3: white overshoot depends on matrix/range. Qualify the actual native
declaration/fallback inputs before applying the PS3.3 partial-range reference.
ffprobe absence alone is not native resolution proof. Keep the qualitative
unclipped-versus-byte discriminator, not a bit-identical cache claim.

The wire sizes64,080/224, listed ROI arithmetic, layered source identity,
owned input without open-intent stamping, existing geometry/statistics reuse
and explicit RGB/index-area units are otherwise coherent at this draft.
These are design readiness findings, not executed product failures. Their
routine resolutions need independent delta review, not a new operator
decision round or an inferred permission to implement queries.
