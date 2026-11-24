# Floor fix review, pass 2

- Commit: 6d8214a0 on work/s49-floor-fix-glm, reviewed as `git diff HEAD~1`
- Worktree: /Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/floorfix
- `git write-tree`: 0e5a577996a2fec8d65cb766c45074100b4a4f74
- CARGO_TARGET_DIR: /Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/target-floorfix
- Reviewer: independent, the implementer was another model

## Disposition of pass 1

| Pass 1 | Disposition | Evidence |
|--------|-------------|----------|
| D1 | Closed | PATCH-PROVENANCE.md:53 and :55 again read `8c7a1c8b...` and `2ed1bf22...`, byte-equal to `git show HEAD~2` of the same lines. The new paragraph at :59 to :63 follows the record's own supersession shape at :142 to :146 ("N of the digests above are historical ... supersede ... remain current, since ... did not touch"). The `mod.rs` and `lib.rs` digests it calls current equal `shasum -a 256` today (`a3e14bca...`, `accfac2f...`). |
| D2 | Closed | :601 to :607 now names the import reorder. `src/jpeg_2000/packet/reader.rs` lines 7 and 8 are `tag_tree::TagTree` then `wavelet::ceil_div_pow2`, and `git show HEAD~2` had them the other way. `cargo fmt --check` over a scratch copy of the whole vendored crate exits 0, so the command formats every file and changes only the eight named, which makes "whole, not hunk by hunk" true. But see finding D2 below on "the eight patched". |
| D3 | Closed | The runner attaches `response.on("error", (error) => finish(error))` at viewer_auto_window_peak.mjs:507 and :554, so the new comment at the test's :467 to :472 is true. The catch is unreachable on a passing run and guards only a dropped listener. |
| S1 | Closed as a smell, replaced by finding D1 | A `limit` string now sits on `bench.auto-window-peak` (catalogue.py:18350), the same `limit: str` field the other 56 entries use, and the guards gate prints it as a `LIMIT` line. The four line numbers 422, 658, 748 and 767 are the four `throw new Error` sites. The reason the limit gives for them is false. |

## Commands and exits

| Command | Exit |
|---------|------|
| `bin/ocelli.sh gate fmt` | 0 |
| `bin/ocelli.sh gate docs` | 0 |
| `bin/ocelli.sh gate lint` | 0 |
| `bin/ocelli.sh gate guards` | 0, ALL GREEN, prints `LIMIT bench.auto-window-peak` |
| `bin/ocelli.sh gate vendor-tests` | 0 |
| `bin/ocelli.sh gate pins` | 0 |
| `bin/ocelli.sh gate provenance` | 0 |
| `bin/ocelli.sh gate prose` | 0 |
| `shasum -a 256 vendor/ritk-codecs-0.6.0/PATCH-PROVENANCE.md` | `a5bca972fcdaed9ec7a734f77207ae13620320ad45c82f560cabe96ea1cc8974`, equal to `RITK_PROVENANCE_SHA256` at scripts/pin_and_size_check.py:125 |
| `cargo fmt --check` on a scratch copy of the vendored crate | 0 |
| Scratch probe, harness mode whose pgrep fake prints two pids, `measureCase` | rejects with `pgrep -P returned 2 pids`, pass |
| Scratch probe, harness mode whose pgrep fake ignores the kill, `signalAllChildrenAndConfirmGone(100, [123])` | rejects with `did not end` after the 5 s deadline, pass |
| `git status --short` at the end | only the untracked node_modules symlink |

## Findings

**D1, Defect.** scripts/guards/catalogue.py:18350 to :18361 and the same text
at docs/runbooks/guard-verification.md:1038. The limit says "The pgrep and
did-not-end throws read the real OS process tree under a real `/usr/bin/time`
child" and that "driving any of the four red needs a real child process rather
than the harness's fakes". Both halves are false. The test's vm harness fakes
`execFile`, which is how `childPids` and `measureCase` call pgrep
(viewer_auto_window_peak_test.mjs:410 to :420), and it exposes `measureCase`
and `signalAllChildrenAndConfirmGone` (:359). On a scratch copy, a harness mode
whose pgrep fake prints `123\n456\n` drives the :658 throw red through
`measureCase`, and a mode whose pgrep fake ignores the kill drives the :422
throw red through `signalAllChildrenAndConfirmGone` after its five second
deadline, both with no real process. The limit also says the byte-length and
padding throws "sit inside `run`, downstream of that child". They are inside
`run` but upstream of it: :748 and :767 run after `writeCaseFiles` and before
the first `measureCase`, which is where `/usr/bin/time` is spawned (:620). What
is true is that no test mode drives :422 or :658, and that the harness does not
expose `run`, which starts with `ensureViewerBinary("release", build)`. Either
state that, or add the two harness modes as probes and narrow the limit to the
two `run` throws.

**D2, Defect.** vendor/ritk-codecs-0.6.0/PATCH-PROVENANCE.md:601. "the eight
patched `jpeg_2000` files were rustfmt-formatted whole" says the patched
`jpeg_2000` set is eight files. The F-270 list just above holds thirteen
`jpeg_2000` files and F-239 adds `src/jpeg_2000/mod.rs`, so fourteen are
patched and eight of them changed under the formatting (ebcot/decoder.rs,
ebcot/tests.rs, image.rs, packet/reader.rs, subband.rs, tests_codestream.rs,
wavelet.rs, wavelet_9_7.rs, per `git diff HEAD~2 HEAD~1 --stat`). The pass 1
text said "in eight `jpeg_2000` files", which was true. Write "eight of the
patched `jpeg_2000` files" or name them, and the supersession paragraph and the
pins digest move with it.

## Counts

floor-fix pass 2: 2 defects, 0 smells, 0 nitpicks

## Verdict

Not clean. All eight named gates are green and the provenance digest pin is
true. Pass 1's D1, D2 and D3 are closed and S1's missing record now exists in
the catalogue's shape, but its stated reason is false (D1), and one rewritten
provenance sentence miscounts the patched set (D2).
