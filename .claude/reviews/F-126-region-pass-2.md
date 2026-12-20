# F-126 review, pass 2

**Reviewed**: Staged tree `820ef45290ff38686c00fb3b09a44c1f69dd1bb6`
against `6b3c85ee972c54de823f168c0f7043ea6fee2f8f`. No unstaged
source. This report is outside the reviewed tree.

**Author / reviewer**: Codex lead / microscope_one. I independently
reviewed the implementation and repairs. I wrote the staged pass 1
report and checked its findings against the repairs. This is a
feature pass only.

**Result**: 0 defects, 0 smells, 0 nitpicks

## Acceptance challenged

AC2 requires positions 2 and 4 in a 2 by 2 by 2 cube to stay
disconnected. They differ on both the row and plane axes. I replayed
the original backward row crossing and independently admitted the
opposite crossing by allowing a positive row step whenever the flat
destination remained in bounds. Both mutants failed the new test,
each for its corresponding seed. The new GPU case needs only one
seed because the shader joins roots in an undirected component.

For AC3 I removed the validity check from the eligibility assignment.
The repaired corridor test now catches the masked zero, even though it
matches the inclusive range. At the native endpoint the default limits
admit zero numerically. A click on the padded column refuses, then a
click on the adjacent eligible column succeeds with the same token.
The exact replay returns the duplicate receipt.

## Evidence

Darwin arm64. The CPU replay uses temporary rustc test binaries and a
minimal error enum as in pass 1. The HTTP test executable is the build
identified in the author's repair log.

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|---|---|---|---|
| `git diff --cached --quiet 820ef452 && git diff --quiet && git diff --check 6b3c85ee 820ef452` | Reviewed tree | Now | 0 |
| `python3 .claude/scratch/S57-mutants.py` | Staged CPU logic and five permanent fixtures | Now | 0 overall, backward wrap and dropped validity each exited 101, restored tests exited 0 |
| Same isolated harness extended in memory with positive row crossing and exclusive upper limit | AC2 and AC1 | Now | Each mutant exited 101, restored five passed with exit 0 |
| `target/debug/deps/ocelli_folder_viewer-d80fd3543a9cc05a segmentation::tests::region_grow_ segmentation::tests::edit_wire_` | Two grow and seven existing editor cases | Now | 0, nine passed |
| Python assertions on `git show 820ef452:examples/folder-viewer/src/more.html` | Schedule introduction, generated headers and workflow leaf | Now | 0, S47 through S50 and separate S57 comparison |
| `node --test examples/folder-viewer/tests/browser/{segmentation-case-receipts,workflow-coverage}.test.mjs` | Receipt and scope tests | Now | 0 |
| `cargo test -p ocelli-compute --test gpu -- --ignored --test-threads=1` | Author's s57-repair log, updated plane fixture | Prior | Author records 0, three passed, none ignored |
| `segmentation.mjs --editing` | Author's s57-browser4 log on pass 1 source | Prior | Author records 0 on Tier C. The More text changed afterward |

## Defects

None open. D1 closed with the two CPU directions and the equipped
fixture. D2 closed with the corrected schedule introduction. D3 closed
with the validity mutation, seed refusal, unchanged output and retry.

## Smells

None found.

## Nitpicks

None.

## Verified clean

The five paths changed since pass 1 comprise the earlier report, three
test files and More. The production region code, shader, editor,
gesture and witness paths were unchanged. AC1 still detects the
exclusive upper bound. AC4 uses a reused bank, reads the logical mask
after the caller submits and has separate device loss coverage.
The nine native cases exercised per-plane rescale, mixed units,
misalignment, workspace refusal, stale revision, history, export and
duplicate handling for AC5 and AC6. For AC7 and AC8 the receipt tests
exercise the three distinct editing controls, corrupted pixels and
scope checks. README and Use retain the same slice default, stack
option and barrier semantics as the reviewed code.

## Limitations and handoff

I did not launch GPU, browser, oracle or wasm builds in this pass.
Only the author ran the new equipped fixture. The earlier live canvas
result does not qualify a rebuilt viewer. The lead owns remaining
feature and sprint checks on the final staged union.
