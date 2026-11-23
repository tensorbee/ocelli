# F-241 native video window component, pass 1

Changes required. Three defects, zero smells, zero nitpicks.

Reviewed GLM full tree `371c81d68ac39462e07792a38fbea6c66e82d6f5` against
approved starting tree `2a3d1bcb5d8314176aad959e795541af3b5caf13`.
Independent policy and consumer reviews are
`/private/tmp/S48-F241-native-window-policy-review.md` by review_f241_identity
and `/private/tmp/S48-F241-native-window-consumer-review.md` by review_f265.
The production factory finding overlaps and is counted once.

D1: session.rs bind::with_session still always constructs try_identity(1)
and Session::new. Only native tests call the new Session::open_video. The
production dedicated video worker therefore keeps generic policy, and the
new owner-required converted draw refuses it. Wire actual lazy video-worker
initialization to explicit video construction before allocation or commands.
Keep generic initialization and failure behavior unchanged. A successful
wasm32 compile does not establish this caller wiring.

D2: commands.rs scans the entire batch for unsupported video operations
before staged semantic application. A LINEAR window with width 0 followed
by Stops now returns the later Unavailable instead of the earlier existing
InvalidWindow. Preserve existing structural parsing and semantic refusal
order while validating every intermediate staged video choice. Keep atomic
refusal and the unsupported-then-supported laundering controls. Add a
competing-semantic-failures regression at the actual command consumer.
The same priority applies within a command: SIGMOID or LINEAR_EXACT with
width 0 retains InvalidWindow. Independent follow-up confirmed that the
existing pixel provider rejects those widths before presentation maps the
error. Apply to staged state first, then validate each intermediate video
choice, with no live assignment until the complete batch succeeds.

D3: the Session test calls a rejected SIGMOID command a refused replacement.
It does not attempt refused source configuration under a nondefault video
window and invert. Existing malformed-stack controls use a generic owner
without checking that choice. Exercise actual successful and refused source
replacement through the production Session source seam and prove the prior
window, invert and accepted source remain recoverable after refusal. Keep
command refusal and source refusal as distinct observations.

The native renderer applies the existing ColourWindow to prepared scratch
before final clipping, preserving stored bits. The owner-ignore and preclip
mutants fail intended render and command-consumer byte assertions. The old
monochrome seed changes legitimately from 255 to 40 because its fixture now
opts into video128/256. Full snapshot validation and generic policy are
otherwise coherent in the bounded source review.

GLM reports restored native suites, lint, format, wasm32 compile and scoped
guards passing with final direct process exits. Root has not replayed this
known-defective checkpoint. Prior piped status was invalid and is retained
only as diagnostic history. No compiled browser artifact or full feature
acceptance follows from these native checks. Existing browser artifacts
still describe the older accepted source. No integration, commit, push or
runtime measurements were performed.
