# F-270 unpublished LLD draft independent review pass 2

Date: 2026-11-15. Draft author: root Codex. Reviewer: Codex worker
/root/review_f241_identity. **0 defects, 0 smells, 0 nitpicks.** Both pass-1
defects are closed. This is approval of the bounded LLD material, not whole
feature completion or quiet-measurement acceptance.

Reviewed unpublished draft SHA-256:
`6e7418deae7b8ce00d7a2bc24417c779e3d15e2f058325753998d95d6b210f75`.
Final matrix remains
`f4925116e55f9855f4e46986223268430e1a2bfc23fae3ac925d9f518804b401`.
Approved plan remains
`d63b1f1a64f2bf1f50a73bd46ebfe9fa482da01d8bcb51cf2759acbe96a6b06e`.
Product evidence remains tied to decoder tree
`a9787d5411018fd15e029174aa01444bd9d3be71`.

The positive-pass capability now explicitly names 31 magnitude bit planes,
maximum magnitude 2^31 - 1, atomic unsupported-domain refusal before shifts
or signed conversion, and the distinct zero-pass all-zero shortcut. It does
not incorrectly classify every larger nominal header budget as invalid syntax.
This closes pass-1 D1 without changing the support contract.

The marker section explicitly states production removes the counter and
heuristic under selected option (a), with the approved D.4.1 fill and C.3.4
BYTEIN rationale. Retained structural checks and the lack of an every-damaged-
stream detection guarantee are clear. The 29-of-360 legal-encode survey is
explicitly prior design evidence, not a result of this final ten-fixture run.
Changed and Identical are now defined against each decoder's own pristine
output, and successful damaged decoding is not presented as correctness.
This closes pass-1 D2.

The complete draft remains consistent. E-2/E-3/E-5/E-6 and reversible E-7/E-8
summaries, geometry, clamp, default-precinct gap and level-32 statements remain
qualified as reviewed in pass 1. Every one of the 42 triple rows, 42 final
disposition/digest rows and 42 four-operand hash rows still matches the pinned
matrix. Before/final counts remain 16/26 and 41/1 decoded/refused, with 25
newly decoded, three-code final maximum and the exact sample/channel counts.
Refusals remain without output metrics or digests.

Current marker populations independently recompute unchanged: six fixtures
6251 XOR/2671 marker, 2669 OFF successes comprising 2667 changed plus 2
identical and 2 further refusals, ON total 2695, OpenJPEG 6239 decoded split
6225 changed/14 identical with 12 refusals. All ten give 9706 XOR/4857 marker,
4855 OFF successes split 4841/14 plus 2 refusals, ON total 4897, OpenJPEG
9679 decoded split 9650/29 with 27 refusals. The prior 2669-changed claim
remains separate, with correct round-5/round-6 provenance and no invented
cause for the historical difference.

The tenth parent remains outside the fixed 42-case matrix. Its hash, the
corrected signed-colour descriptor/population and all 11036 truncation lengths
are correctly qualified. Stored per-length classifications/digests are distinct
from executed caller/sentinel guarantees and retained raw error/trace limits.
No failed setup or unqualified source assertion is promoted to gold.

Own read-only calculation scripts and exact exits are retained in
`/private/tmp/S48-F270-LLD-review-pass2-evidence`. The full table/hash/comparison
script and full marker-population script each execute with exit 0. Their
numeric proof matches pass 1 exactly. The pass-1 physical-byte audit of 12
sources, 42 encoded/reference pairs and 57 retained decoded output files is
prior evidence on unchanged pinned inputs, not a new codec execution here.
The reviewer authored earlier temporary measurement/validator groundwork.
Root authored this draft and independently reviewed the validator repair, so
this is independent draft review rather than self-approval of that repair.

The draft remains unpublished and unchanged by this reviewer. Quiet AC12,
final feature verification/profile and integration remain open in the text.
No decoder/build/catalogue/benchmark, GPU/browser, GLM or nested-agent action
occurred, and no source, index, raw record or draft was edited. Publishing the
reviewed LLD under the approved plan does not by itself complete F-270.
