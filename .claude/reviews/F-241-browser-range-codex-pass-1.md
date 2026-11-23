# F-241 range ownership controls, pass 1

Changes required. Three defects, zero smells, zero additional nitpicks.

Reviewed GLM tree `a23f1a8365985404ae7629c52e598e2c1d1c68c0`, browser
SHA256 `9550097347903d782b10de6625c0d9e9742d4d3a25f8a8ce754d02d7e85dabaa`,
against accepted7de8b1e1. Root independently passed syntax and all43 checks
with stable source/index/artifacts. Independent reviewers
review_f241_identity and review_f265 checked the new rows and preservation.

D1: the range rows never register or compare actual named ring history.
The task explicitly requires preservation before valid replacement. Add
the real event records and compare them after malformed refusal and its
observation barrier. Preserve actual original shown reply history as well.
The existing B2a observer belongs to different rows and cannot supply this.

D2: the post-refusal epoch comparison rereads historical openedLog[0].
It does not observe the current worker source epoch. After observation-only
state/pixel preservation, use the real unchanged64-square resize pattern:
own geometry, changed false, current worker epoch/index and zero decode,
with no publication/history change. Qualify the claim as the current worker
identity, not an invented direct Session epoch read. No new getter is needed.

D3: crop publication is qualified only by metadata, logical index, matching
worker/DOM hashes and opacity. Retained identity pixels can pass those
observations under a new crop label. Add a physical source discriminator
for crop seed/publication, bound to the current row's own canvas and witness.
An independent synthetic-fixture decode finds chromatic pixels in crop
frame2 and none in identity frame50. The neutral identity fixture therefore
provides a meaningful stale-image candidate. This classification is not an
exact FFmpeg-to-production colour parity claim or a new tolerance.

The actual range controls are sound: own native20 preserves the getter and
successful opposite-source adoption clears it immediately, including the
numerically still-valid1..2 range moving to60 samples. Cleanup is sound and
earlier41 check bodies remain unchanged. Repair the three evidence gaps
without broadening the source/API scope. No feature acceptance is claimed.
