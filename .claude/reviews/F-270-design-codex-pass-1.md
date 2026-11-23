# F-270 design review, pass 1

**Reviewed**: coordinator-repaired draft, SHA-256
`f7cb17f92bd94f6c33adcb20efeb5b47010b5a798e9d6e89f5d55ed64971dfcc`.
**Author / reviewer**: GLM drafted the plan, the Codex coordinator applied
the recovered round 7 brief and operator decision, and a separate Codex
agent reviewed those changes independently.
**Result**: 1 defect, 0 smells, 0 nitpicks.

## Acceptance challenged

Challenged the removal rationale against the recovered pixel-comparison
counts, rather than equating decoder success with correct output. Traced
the selected branch through AC17, the published-test disposition, the
counter's real reader and the required damage-catalogue procedure.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| Read round 7 repair brief and repaired policy, acceptance, verification and decision sections | Plan hash above, recovered `glm-F-270-s48d7.md` | Now | Read. Removal is selected and pixel classification is required |
| Read real heuristic and BYTEIN fill branch | Vendored decoder at current design-worktree source | Now | Read. Threshold is the counter's consumer and the fill branch is separate |
| Python arithmetic on independently supplied review counts | Literal counts from recovered brief | Now | 0. Legal sweep sums to 360, T=2 refuses 29, T=14 refuses 6, marker buckets sum to 3170 |
| Pixel catalogues, OpenJPEG comparisons and patched decoder measurements | Historical reviewers' results, attributed in the draft | Prior receipts only | Not rerun in this bounded repair review |

The count union is `26 + 2671 - 2 = 2695`, about 43.1131 percent of 6251.
The pixel buckets `3158 + 10 + 2` total 3170, and `2669 + 2` total 2671.
These arithmetic checks do not reproduce the underlying decoder experiment.

## Defects

### D1, the surviving recommendation still falsely claims zero detection

**Where**: recommendation at line 570, under the historical question.

The draft still says the measured damage-detection power is zero. The
recovered round 7 brief explicitly required removing that assertion. The
new amendment and selected option correctly record thousands of
pixel-changing damaged decodes that the heuristic refused. The zero claim
therefore conflicts with both the supplied evidence and the same plan's
corrected rationale. Labelling the question historical does not identify
this particular sentence as a discredited observation.

**Repair**: delete the false zero-detection rationale or mark it explicitly
superseded by the pixel comparison. Keep the actual reason for selected
removal, valid-input compatibility and the standard's fill rule, alongside
the measured detector lost. Label the old pending-operator status and
keep-branch instructions consistently as superseded history. Do not alter
the selected removal, structural refusals or quantitative evidence to make
the recommendation easier to state.

## Smells

None recorded.

## Nitpicks

None recorded.

## Verified clean

The operator decision selects removal of the check and counter. The changed
catalogue interpretation distinguishes changed pixels, identical pixels and
refusals, and preserves attribution to the earlier reviewer. The legal-input
threshold distribution and measured compatibility cost agree arithmetically.
AC17 provides the selected test rewrite and a fill mutation, and preserves
the structural refusal controls. Verification now requires per-case pixel
comparison rather than status-only buckets. The source inspection supports
removing the consumer and counter without replacing BYTEIN's fill algorithm.

## Limitations and handoff

This pass reviews the recovered decision repair and its acceptance mapping.
It does not recertify every historical T.800 transcription or independently
rerun the full numerical matrix, exhaustive damage catalogue, OpenJPEG tool
comparison or performance measurement. No OpenJPEG source was opened.
The draft's required catalogue rerun and final post-fix pins remain evidence
obligations with their stated execution stages.

No new operator choice is needed. Correct the stale false rationale and
review that edit. No patient data or F-273 plan was opened. No plan/product
edit, staging or commit was performed by this reviewer.
