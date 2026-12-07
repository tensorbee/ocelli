# F-260 independent Mac review, pass 2

**Author / reviewer**: Root integrator and implementation worker / independent `/root/mac242`.
**Reviewed source**: Exact remediation tree `09c417991ad5a9a20dea8aea92f0fb5474964cde`. The frozen diff from pass 1 tree `7ccfef4d991e2c9d7d05ec1e3077a632f8429b67` has SHA-256 `0a97deb703d7060586b75132932f2a1f45c5bca9f1a2403b93e34a49bcaf1f94`.
**Result**: 0 defects, 0 smells, 0 nitpicks in this independent pass. Pass 1's findings and baseline evidence remain recorded.

## Acceptance challenged

The public remote selection path restarts the timer after admitting a nonduplicate selection. Actual frame publication restarts it again for the active shown instance. The existing report stays attached to the instance for frame reuse. Each automatic attempt now refuses while the remote owner has a queued frame, the pair is busy, or the selected frame has yet to publish. A terminal failure on a retained stage permits the report after outstanding work settles. The existing open file and thumbnail gates remain. At the shared worker post, after the reader import, the live generation and quiet token must still agree. An explicit Headers action can promote the current matching job and preserve its one pending correlation. A retired owner cannot promote or commit another target's reply.

The real browser test now uses the public remote scrubber, repeats six same-instance selections across the quiet interval, and waits for the expected published frame after each. The previous release reproduces premature posting on this case. The positive browser rerun belongs to the implementation owner and was still pending when this source review completed.

## Independent replay

- `/private/tmp/f260-checks-quiet-replay.mjs` ran the exact frozen functions. Queued, busy and selected-but-unpublished states all held the automatic request. Publication started a fresh interval and the resulting quiet path posted once. The cache survived another selection. Activity while the reader import was pending refused the stale automatic submission. A terminal frame failure released the automatic gate after no work remained. Explicit promotion posted once even when activity moved the token after the import began.
- `/private/tmp/f260-checks-quiet-mutations.mjs` ran the same replay over isolated copies. Removing the remote busy check, removing the post-import check and keeping the unpublished condition active after terminal failure each failed behaviorally. The unmodified version passed before and after the mutation controls.
- `/private/tmp/f260-checks-ownership-pass2.mjs` reran the earlier cancellation checks against the exact repaired source. Retiring the open aborted its pending `FileReader`, terminated a transferred local Worker once, ignored the late result and accepted a fresh report. Aborting the older remote correlation preserved its null result even when its stored handler was invoked late.

The source-only review does not issue a feature receipt. No browser or Cargo process was launched by this reviewer.
