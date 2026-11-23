# F-270 marker catalogue review, Codex pass 4

Date: 2026-11-15
Implementation repair author: Codex worker /root/review_f241_identity
Independent reviewer: Codex root
Scope: final-source measurement publication repair, not decoder code or quiet timing acceptance.

## Counts

0 defects, 0 smells, 0 nits.

## Review

The current README, validator and derived JSON distinguish the plan's round-5 status-only record from its round-6 independent pixel comparison. They preserve the prior recorded 2669 changed decodes, separately report current 2669 successful OFF decodes as 2667 changed plus 2 identical and 2 further refusals, and explicitly make no causal attribution without a controlled study. The retained per-length evidence is described as statuses and digests, with separate executed caller and sentinel observations. It is not presented as retained raw errors and traces.

Current per-fixture Ocelli and OpenJPEG classifications are derived from the raw records and each fixture's own pristine digest before aggregate conservation and historical comparisons. The historical comparison uses only declared common population and refusal quantities. It does not force current pixel classifications to match the historical claim.

Root independently constructed fresh isolated publication directories, leaving original raw records unchanged. The identical published validator returned 0 for clean data and 1 for each isolated summary changed+1, OpenJPEG changed+1 and marker+1 control. Results and logs are under /private/tmp/S48-F270-root-publication-review-w00ml6cn. The implementation author's separate restored control also returns 0. Root reran verify-protected.py, exit 0, checking 25 protected files, all ten XOR files, all ten truncation arrays with 11036 lengths, manifest entries, product/index identity and the final matrix identity.

Reviewed validator SHA-256: 04a344d7a6484329150ec0f3deda734abd06c1b91d91b7c316e0157a43a5c359. Current handback is /private/tmp/S48-F270-marker-codex-repairs/HANDBACK.md. Earlier independent caller, actual isolated-source builds, numerical observations and binary evidence remain prior evidence on unchanged material, not new executions in this review.

## Remaining acceptance

The bounded measurement publication findings are closed. Quiet AC12, final LLD publication, the feature verification profile and integration remain open. No timing, GPU, browser, decoder rebuild or catalogue execution was performed by this review. Root's unpublished LLD draft still needs its pending catalogue placeholders replaced with the reviewed evidence and an explicit quiet-measurement limitation.
