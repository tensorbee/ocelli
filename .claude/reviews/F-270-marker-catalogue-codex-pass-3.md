# F-270 marker catalogue review pass 3

Date: 2026-11-15. Publication author: GLM. Coordinator: root Codex.
Reviewer: independent Codex worker `/root/review_f241_identity`.
**2 defects, 0 smells, 0 nitpicks. Changes required.** This bounded review
covers publication and reconciliation changes. Valid decoder measurements
and the previously approved actual-caller repair are not reopened.

## Pinned identities and unchanged evidence

Product worker `/private/tmp/ocelli-s48-f270`, frozen tree
`a9787d5411018fd15e029174aa01444bd9d3be71`, base `bcb40b67`.
Measurement `/private/tmp/S48-F270-marker-only-final`.
Author log `/private/tmp/S48-glm-F270-marker-review2-publication-repairs.log`.

| Current publication | SHA-256 |
|---|---|
| README.md | `bc1117d1766af79c9b907758364e25320ba8154ed988392a58876fc53a5b8607` |
| reconcile.py | `4dfb196a3dbec2c1e45ea1c2630896d1ad1427116878cc45f6b4764dc9ecf5db` |
| reconciliation.json | `d871fbbfbe9b2068681c0b358a95a392e033e3ca6e1b0a6ef91b6d6d76d56023` |

The pass-2 archive matches the exact reviewed README, reconciliation script,
derived JSON, catalogue and summary hashes. Current `summary.json` remains
`90535ee7071bf36d35fa65c8848340db19550587d89f2f1e1d2f506f1e7c5655`.
`catalogue.py`, `adapter_probe.rs`, construction/deployment scripts, both
probe binaries and all manifest entries match pass 2. Full source closure,
shared instrumentation and the sole marker toggle remain unchanged.

All ten XOR files individually match the previously pinned bytes. All ten
embedded truncation arrays individually match the archived summary, including
every one of the 11,036 length/class/digest records. This explicitly covers
the truncation data omitted from the author's narrower combined manifest.
That combined manifest also independently reproduces
`4229cb84a30ba6cebc1943dec44ccf4c0b82309dcccdbd49afbf75b09c90fcb2`.

The current six-fixture and all-ten aggregates recompute exactly. The current
six split remains 2,667 changed plus 2 identical among 2,669 OFF successes,
with two additional structural refusals. No raw measurement change was found.

## D1: historical provenance and causal attribution remain inaccurate

The main distinction is improved: the prior recorded 2,669-changed claim is
now separate from the final reconstruction's 2,667-changed plus 2-identical
classification. However README reconciliation, the script docstring/comment
and appended progress all say the round-6 era's driver was status-only and
use that to explain the lack of an old changed/identical split.

The frozen plan explicitly distinguishes these stages. Lines 135 and 136
say the coordinator corrected the status-only interpretation using the
**independent round-6 pixel comparison**. Line 319 says the **round-5** driver
was status-only, then attributes the 2,669 wrong-pixel figure to round 6's
independent comparison. Calling that earlier pixel evidence status-only is
false provenance, even while labeling its reported figure a prior claim.

The script also describes the difference as the reconstruction fixes'
"measured effect", including in generated reconciliation.log. This bounded
publication work did not perform a controlled earlier-versus-final replay
that attributes the changed classifications to a particular cause. Separate
historical and current observations establish a difference between recorded
classifications, not that causal explanation.

Describe the prior figure precisely as the frozen plan's reported independent
round-6 pixel comparison. If its underlying split or detailed records are
not independently reconstructed here, state that limit without denying the
pixel measurement existed. Report the current-versus-prior classification
difference without assigning its cause. Apply this consistently to README,
script comments/output and current progress/handback. Preserve archived
history and valid current data.

## D2: revised reconciliation accepts inconsistent current pixel counts

Removing false historical labels was appropriate. Removing the current pixel
checks along with them weakens the validator. `aggregate()` trusts most
summary values, while `main()` now checks only four common historical
population/refusal quantities. It performs no independent current-record
consistency check for changed/identical aggregates.

The reviewer executed these isolated controls with the exact current script,
identical raw XOR records and a copied summary. Author evidence was untouched:

| Control | Current validator exit | Result |
|---|---:|---|
| Unmodified current evidence | 0 | Exact derived JSON reproduced |
| Increment ct12_n1_r8 changed by 1 | 0 | No problems, six changed becomes 2668 |
| Increment ct12_n1_r8 opj_changed by 1 | 0 | No problems, six OpenJPEG changed becomes 6226 |
| Increment ct12_n1_r8 marker_refused by 1 | 1 | Common-quantity mismatch detected |

The first corrupted summary makes six OFF successes 2,670, plus two refusals,
against only 2,671 marker cases. The second makes OpenJPEG changed plus
identical exceed its decoded total. Neither changes any actual per-case
record, yet both are published with an empty problems list and success.
The archived pass-2 validator exits 1 for both same corruptions, demonstrating
a regression in the repair rather than a newly requested decoder gate.

Keep historical comparisons limited to their legitimately shared quantities,
and separately validate current aggregates from the actual current per-case
records, including pixel classes/digests and count conservation. Current
expected controls may be named as current controls rather than historical
claims. Bad current classifications must not be masked by a narrower set of
historical comparisons. No tolerance, product or raw-data change is needed.

## Closed publication defect and verification bounds

Pass-2 D2 is closed. README now accurately identifies the retained truncation
fields and says no raw per-call errors, sentinel flags or traces were retained.
It separates the probe's executed sentinel assertion and the reviewer's dynamic
replays from those stored fields. The two caught refusals are correctly outside
the 4,855 OFF successes. Constructor refusals remain separately identified.

Own scripts and outputs are in `/private/tmp/S48-F270-marker-review-pass3`:

- `python3 .../check.py`, exit 0, checks archives, every XOR/truncation record,
  source/binary/manifests, exact clean regeneration and isolated negative
  controls. It invokes the unchanged pass-2 independent full record/mask
  recomputation, also exit 0.
- Archived-validator replay on the same two bad copied summaries, exit 0 for
  the review script, with actual validator exit 1 in each case.
- Independent raw-set hash recomputation, exit 0, reproduces the author's
  combined digest.
- Read-only product cached diff against a978 and unstaged diff, exit 0 each.

The reviewer read the complete current README and reconciliation script/JSON,
current progress amendment and author handback. The reviewer authored the
prior matrix groundwork supplying nine pins. This review independently checks
GLM's publication and record preservation, not that earlier measurement's
independent acceptance.

No new build or runtime decoder test was needed or claimed for these prose
and derived-record edits. The pass-2 fresh builds, 1,192 actual calls covering
all 596 formerly bypassed lengths, constructor controls and representative
XOR/OpenJPEG replays remain prior evidence on unchanged material. No author
record, product, index or fixture was edited. This report remains unstaged.
Quiet AC12, final LLD publication, profile and integration remain outside this
measurement approval. No whole-story completion is asserted.
