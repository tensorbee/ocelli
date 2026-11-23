# F-241 native video window component, pass 2

Accepted bounded native component. Zero defects, zero smells, zero nitpicks.

Reviewed GLM full tree `29fbee9bdddc050cded9b5b414052a69751778a0` against
unapproved `371c81d68ac39462e07792a38fbea6c66e82d6f5`. The approved plan stays
SHA256 `3d2efb9312b1aca91bc5d62ba16a561147e6ef2367c98e19fa8299f858b86037`.
Independent reports by review_f241_identity and review_f265 are
`/private/tmp/S48-F241-native-window-repair-policy-review.md` and
`/private/tmp/S48-F241-native-window-repair-consumer-review.md`, both clean.

Root independently ran 14 scoped checks with direct process exits, complete
logs and stable source/index identity. They passed: format, viewport tests
107, converted CPU tests 24, wasm default tests 61, wasm video-feature tests
127, three crate lint checks, wasm32 video compile and lint checks, and the
content, prose, unsafe and bindgen guards. Evidence is
`/private/tmp/S48-F241-root-native-window-29fbee9b/results.json`.

D1 is closed. Actual lazy bind initialization calls the same feature-selected
initializer exercised under both host configurations. Video chooses its
explicit owner before allocation or commands, with no generic fallback.
Generic construction remains 40/1. The initializer mutant fails the intended
video-policy assertion. Native execution of that shared body and wasm32
compilation are separate evidence from actual browser wasm execution.

D2 is closed. Existing command semantics apply to cloned state first, then
each intermediate video choice is validated before proceeding. Live state
commits only after the whole batch passes. Invalid widths retain their
errors within unsupported-function commands and before later unsupported
operations. Valid unsupported choices cannot be laundered by a later valid
choice. The competing-error control and ordering mutant establish this.

D3 is closed. A nondefault 20/40 invert-on owner now crosses actual foreign
and owned configure_stack refusals and a successful replacement. Refusal
preserves the old source state and recoverability. Accepted replacement
retires its committed samples normally, then draws through the same owner.
The old rejected-window labels are corrected. Identical recommitted RGB and
an allowed idle retained draw are not claimed as distinct-image or fresh
publication oracles. State, epoch, cache clearing and owner checks establish
the bounded source-replacement requirement.

The renderer and converted CPU fixtures remain byte-identical to pass 1.
Their owner-ignore and preclip semantic negatives remain applicable. Cached
300 windows to 129 before the final byte clip, and finite negative stored
values retain their bits. No second owner, transform or frame cache was added.

Final author logs use direct child exits after earlier pipeline statuses
were rejected. The full renderer author run reports 257 passed and 106
preexisting platform or feature skips. Root's execution here is the explicit
CPU suite, with no claim that those skipped tests ran. One format-only
failure was corrected before final verification. Historical failures and
the unapproved candidate remain preserved.

This component is source and native acceptance only. The primary browser
artifacts are unchanged and do not contain this repair. Full-tree component
reconciliation, release artifact linkage, browser controls and remaining
feature obligations still apply. No whole-feature integration, ledger,
commit, push or runtime measurement is claimed.
