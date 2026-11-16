# F-270 unpublished LLD draft independent review pass 1

Date: 2026-11-15. Draft author: root Codex. Reviewer: Codex worker
/root/review_f241_identity. **2 defects, 0 smells, 0 nitpicks.** Numerical
and formula checks pass. Two approved capability/decision disclosures need
completion before publication. No draft or source edit was made.

## Exact reviewed evidence

- Unpublished draft SHA-256:
  `9ca60c7bc196f2eeea789f76e4e9b42f02245078cc1bb086fece19b034cdb71d`.
- Final 42-case matrix SHA-256:
  `f4925116e55f9855f4e46986223268430e1a2bfc23fae3ac925d9f518804b401`.
- Approved final plan SHA-256:
  `d63b1f1a64f2bf1f50a73bd46ebfe9fa482da01d8bcb51cf2759acbe96a6b06e`.
- Final decoder tree: `a9787d5411018fd15e029174aa01444bd9d3be71`.
  Before: commit `bcb40b67de72f7682c7499105e0a81e369389726`.
- Current marker summary SHA-256:
  `90535ee7071bf36d35fa65c8848340db19550587d89f2f1e1d2f506f1e7c5655`.
  Validator SHA-256:
  `04a344d7a6484329150ec0f3deda734abd06c1b91d91b7c316e0157a43a5c359`.

The reviewer authored the earlier temporary matrix groundwork and validator
repair. Root authored this LLD draft and independently reviewed the validator
repair in marker publication pass 4. This review is independent of the draft's
author, not a new independent authorship claim for those earlier instruments.

## D1: state the actual positive-pass coefficient capability limit

Draft lines 30 through 32 say budgets above the supported signed representation
refuse, without naming that representation or the numerical limit. The approved
coefficient-domain amendment explicitly requires the LLD to name the conservative
positive-pass limit. The final implementation declares
`MAX_MAGNITUDE_BIT_PLANES = 31`.

State that positive-pass code blocks support at most 31 magnitude bit planes,
with larger budgets refusing atomically before shifts or signed conversion.
Also preserve the distinction that the zero-pass all-zero shortcut is not
rejected merely for a large nominal budget. This is a capability bound, not
invalid-syntax classification or a new tolerance. No implementation change is
requested.

## D2: make the production marker decision and damage interpretation explicit

The new section correctly describes an isolated check-on/check-off experiment,
but never explicitly says which behavior production uses or why. Readers must
infer production removal from the word restored. The approved LLD impact and
selected operator option require the actual disposition and its D.4.1/C.3.4
fill rationale, not only the ablation method and numbers.

State that production removes the synthesized-marker counter/re-read rejection
under selected option (a), and explain the approved reason: synthesized fill
must continue for the declared symbols, and this count heuristic also rejects
legal rate-truncated segments. Retain the structural checks and explicitly
avoid claiming every damaged stream is detected. This makes the actual
compatibility/damage-detection tradeoff reviewable.

In the same interpretation paragraph define Changed/Identical as comparison
with each decoder's own pristine output for that fixture. The matrix above
uses comparisons against source and OpenJPEG, so leaving the damage table's
comparison baseline unstated can imply the wrong correctness claim. State that
these successful damaged outputs are not correctness results. The actual
numbers and classification data require no change.

## Formula and complete numerical checks

E-2, E-3, paired E-5 expansion and signed nonzero E-6 bias match the approved
transcription and actual dequantization provider. The selected exact-integer
r=0 class, other r=1/2 class, zero behavior and reversible E-7/E-8 description
are consistent. Geometry statements match the amended B-14/B-15, origin-aware
synthesis and zero-precinct distinction. The default-precinct interoperability
refusal and maximum decomposition level 32 are qualified correctly. No new
external standard lookup or decoder execution is claimed.

Every one of the 42 triple rows, 42 disposition/output-digest rows and 42
four-operand hash rows matches the pinned JSON exactly. All signs and channel
orders match. Signed-sum identities hold on every decoded channel. Counts
reproduce: before 16 decoded/26 refused, final 41 decoded/1 refused and 25
newly decoded. The maximum final difference against OpenJPEG is three stored
codes. Sample counts are 4096 per channel except odd65_rev_n3 at 4095.
Refusals retain no output digest or pixel metric.

The reviewer also read the retained actual operand bytes, without running any
codec: all 12 source hashes and source-to-native conversions, 42 codestream
and OpenJPEG reference pairs, and 57 retained pre/post decoded output files
reproduce their hashes. All three comparisons and channel metrics independently
recompute from those bytes. Generator, generator-record, plan and installed
OpenJPEG binary hashes match the recorded identities. All 41 final decoded
hashes match the earlier snapshot records as stated, with the actual final
replay remaining the qualifying execution.

Marker records independently sum to:

| Population | XOR | Marker | OFF successes | Changed | Identical | OFF further refuses | ON total refuses | OpenJPEG decoded/changed/identical/refused |
|---|---:|---:|---:|---:|---:|---:|---:|---|
| Six | 6251 | 2671 | 2669 | 2667 | 2 | 2 | 2695 | 6239/6225/14/12 |
| Ten | 9706 | 4857 | 4855 | 4841 | 14 | 2 | 4897 | 9679/9650/29/27 |

The exact six-fixture membership, three pristine refusals, sc16's 2921 cases
and 1687 marker split of 1685 changed plus 2 identical, 11036 physical
truncations, and parent hash/outside-42 qualification all match. The prior
round-5 versus independent round-6 provenance is correct. Prior 2669 changed
is distinct from current 2667 changed plus 2 identical and 2 further refusals,
with no unsupported causal claim.

Truncation evidence limits are accurate: joint per-length classifications and
digests are retained, while raw errors/traces/individual guards are not. Caller
and sentinel guarantees are attributed separately to actual execution and
replay evidence. The root publication pass-4 clean review and author handback
support the quoted validator outcomes. Those prior process runs were not
reexecuted here.

## Own commands and bounds

Evidence directory `/private/tmp/S48-F270-LLD-review-evidence`:

- `python3 .../check.py`, actual exit 0, complete draft-table comparison,
  dispositions, digest fields, counts and algebraic signed-sum checks.
- `python3 .../raw-audit.py`, actual exit 0, independent retained-byte
  hash/conversion and all-channel metric recomputation. No decoder or tool
  binary was executed.
- `python3 .../marker-check.py`, actual exit 0, complete current per-case
  population/classification sums and parent/signed-colour checks.
- Read-only product cached diff against a978 and unstaged diff, exit 0 each.
  The actual 31-plane constant and absent production marker counter were
  confirmed in the final source.

The draft remains unchanged at its pinned hash. Quiet AC12 is still unacquired.
Final feature verification/profile and integration remain explicitly open.
No benchmark, GPU/browser, decoder build, catalogue, GLM invocation, nested
agent, product/index edit or publication occurred. The two requested prose
corrections do not change any measured data, operator choice or tolerance.
