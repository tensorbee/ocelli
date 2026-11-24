# Floor fix review, pass 1

- Commit: c0503df1 on work/s49-floor-fix-glm, reviewed as `git diff HEAD~1`
- Worktree: /Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/floorfix
- `git write-tree`: 761dbe63d68931d42915c36a2880751e38c611c1
- CARGO_TARGET_DIR: /Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/target-floorfix
- Reviewer: independent, the implementer was another model

## Commands and exits

| Command | Exit |
|---------|------|
| `bin/ocelli.sh gate fmt` | 0 |
| `bin/ocelli.sh gate docs` | 0, ALL GREEN, 4 dead_code warnings from vendored ritk-codecs and no error |
| `bin/ocelli.sh gate lint` | 0 |
| `bin/ocelli.sh gate guards` | 0, the five new probes report red, census 1751 refusals all claimed, 0 watched by nothing |
| `bin/ocelli.sh gate vendor-tests` | 0 |
| `bin/ocelli.sh gate pins` | 0 |
| `bin/ocelli.sh gate provenance` | 0 |
| `bin/ocelli.sh gate prose` | 0 |
| `cargo test -p ocelli-pixel` | 0, 200 passed, 0 failed |
| `git diff --quiet HEAD` at the end | 0, only the untracked node_modules symlink |

## Checks

1. Vendored .rs changes. Stripping all whitespace and then every comma before a
   closing bracket gives identical token streams for seven of the eight files.
   `packet/reader.rs` differs only by its `use` lines, where `tag_tree::TagTree`
   now precedes `wavelet::ceil_div_pow2`. Import order has no semantic effect,
   so no code changed. Every new digest in PATCH-PROVENANCE.md and
   `RITK_PATCHED_HASHES` equals `shasum -a 256` of the file now, and
   `RITK_PROVENANCE_SHA256` equals the record's own digest (90eb1642...).
2. Docs. The original failure was one error, a public doc on
   `auto_window_frame` linking to the `pub(crate)` `unpack_strided`. Plain text
   is the right fix because the target is crate-private. The vendored items are
   `dead_code` warnings, not doc-link warnings and not errors, so leaving them
   is correct. The implementer's description of them as doc-link warnings is
   loose but harmless.
3. ESLint. Only the two instrument files gain globals (`fetch` for the runner,
   `queueMicrotask` and `setImmediate` for its test). `Buffer` is imported from
   `node:buffer` as ten other bench files do. No rule is disabled. The empty
   block is filled with a comment, which satisfies `no-empty`, but the comment
   text is false (finding D3).
4. Guard catalogue. Each of the five substituted conditions occurs exactly once,
   so `Sandbox.substitute` cannot hit the wrong site. I reproduced two probes
   by hand on a scratch copy: `hwm-integer` exits 0 unmutated and 1 with
   `if (match === null) {` disabled, and `case-validity` exits 0 unmutated and
   1 with `if (failures.length > 0) {` disabled. The gate itself reports all
   five red. The four unprobed claims are not exercised by the covered_by test
   (finding S1).
5. Behaviour. The Rust is token-identical modulo import order. The added
   `Buffer` import binds the same object as the node global. The test's
   try/catch restructure is equivalent. No behaviour changed.

## Findings

**D1, Defect.** vendor/ritk-codecs-0.6.0/PATCH-PROVENANCE.md:53 and :55. The
F-239 section's `image.rs` and `packet/reader.rs` digests were historical
(8c7a1c8b... and 2ed1bf22..., already different from F-270's) and have been
overwritten with today's post-F-270 formatted digests. The F-239 section now
claims F-239's patch produced bytes that carry F-270's patch, and it
contradicts :588 to :589, which says those two files "take new digests" under
F-270. The record's own convention at :142 to :146 keeps the old digest and
says which later section supersedes it. Restore the two F-239 digests and, if
wanted, add one sentence that the F-270 section's digests supersede them.

**D2, Defect.** vendor/ritk-codecs-0.6.0/PATCH-PROVENANCE.md:594 to :598. The
new paragraph says rustfmt changed "whitespace, line breaks and rustfmt's own
trailing-comma placement ... and nothing else". It also reordered two imports
in `src/jpeg_2000/packet/reader.rs:7-8`. Add import order to the list. The
same paragraph says "the patched hunks" were formatted, while `cargo fmt`
formats whole files, which is worth one word of care in the same edit.

**D3, Defect.** tools/bench/tests/viewer_auto_window_peak_test.mjs:466 to :470.
The new comments say the error emission is unhandled and "has no listener by
construction", and that swallowing it is what keeps the test alive. Both
response readers attach `response.on("error", ...)` at
tools/bench/src/runners/viewer_auto_window_peak.mjs:507 and :554, so in a
passing run the emission has a listener, nothing throws and the catch is
unreachable. The catch only matters for a regression that drops the listener.
The comment should say that.

**S1, Smell.** scripts/guards/catalogue.py:18237 (`bench.auto-window-peak`).
Four of the nine claims have no probe and rest on
`covered_by=("tools/bench/tests/viewer_auto_window_peak_test.mjs",)`: the
"did not end" throw at runner :421, the pgrep count throw at :657, the byte
length throw at :747 and the padding throw at :766. That test exercises the
same-worded `caseValidityFailures` pushes and `isPinnedTrailingPadding`, never
these throw sites. Mutation on a scratch copy: disabling the :747, :766 and
:657 conditions together left the covered_by test at 15 pass, 0 fail. This
fits census check f, which only asks that the test reaches the file, so it is
not a defect against the harness rules. It is still four refusals counted as
watched that no test drives red, which is what check 4 asked about. Probe the
pgrep and byte-length throws, or record a `limit` naming those four as
unexercised.

## Counts

floor-fix pass 1: 3 defects, 1 smell, 0 nitpicks

## Verdict

Not clean. The gate fixes themselves are correct and every named gate is
green. The vendored code is unchanged in substance and every digest is true.
The provenance record's F-239 history (D1), the rustfmt paragraph (D2) and the
test comment (D3) are false prose and block, and S1 blocks under the severity
table.
