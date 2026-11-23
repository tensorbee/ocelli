# F-241 held-copy close control, pass 1

Accepted bounded component with one nit to close in the next slice.
Zero defects, zero smells, one nitpick.

Reviewed GLM full tree `784ff45890a666754e92527ee3f31f2c0b319e45`, browser
SHA256 `145891592ae27eeeeea9cd1ddf21efb0cdf5f43b4dcc4445e824755143ebffbf`,
against accepted range tree `a9f65dfaa7fb3b144ff8a21be83771233277bfa4`.
Root independently passed syntax and all 44 browser checks with stable
source, staged tree and compiled artifacts. Replay results are in
`/private/tmp/S48-F241-root-browser-closeB2c-784ff458/results.json`.
Independent lifecycle and physical reviews are
`/private/tmp/S48-F241-copy-close-lifecycle-review.md` by review_f241_identity
and `/private/tmp/S48-F241-copy-close-physical-review.md` by review_f265.

The public held show refuses Released17 before copy release. Its actual
native shown refusal is separately bound to the same request. The worker
barrier follows production release, and the exact held frame remains live
until the original copy layout is released. Original close occurs once,
followed by a worker continuation barrier and a second exact-object check.
Session selection5 and retained producer index3 are distinct observations.
The publication witness here reads producer state and physical pixels, not
native commitment or live source ownership. Metadata, shown and named ring
histories and full bitmap hashes remain unchanged. Later setFrame17,
new open0 and state resize refuse locally without posting. Prior 43 check
bodies are byte-identical and row cleanup retains the established discipline.

N1: after-close and after-copy-release witnesses compare producer index,
revision and full RGBA hashes but do not explicitly compare width and height
with the saved seed extent. Current worker and DOM extents agree, but a byte
hash does not encode image dimensions. Add seed width and height equality
at both boundaries in the next GLM support-close slice, then replay and
review the combined candidate. This is not a whole-feature approval.

Two author diagnostic runs failed because of a nested unevaluated Promise
and a decode baseline captured before the held show's own decode. Their
observer and baseline repairs are appropriate. The final author run and
root replay both passed 44. These diagnostics are not semantic mutants.

Only the copy-close row is accepted here. Support-close, worker error,
adoption and stale-command controls, native integration and remaining
feature acceptance are open. No new release package, performance or memory
measurement, canonical product integration, commit or push is claimed.
