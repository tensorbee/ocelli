# F-322 review, pass 5

**Reviewed**: 106d86c2dd7f5ee63ccbe5b728f846cc433c5210 through staged
tree c274cb58aeeee7203b188b6dcda39a3e20eb4693. Index and working tree
matched before this report. Delta from pass 4 at
48b8f3ee6eb5409056aa5f730f0f61db863f74de.

**Author / reviewer**: Codex root / independent Codex review agent.
I wrote the pass 4 review. I independently reviewed the author's
provenance checker, regression test, plan amendment and guard LLD.

**Result**: 0 defects, 0 smells, 0 nitpicks

## Acceptance challenged

The guard must evaluate the same snapshot under the same rules, preserve
all refusals in the original order and fail if a worker cannot finish.
I delayed the first batch to let later batches complete first. I then
injected an exception and a process exit in the second batch, separately.
Both failures propagated before the checker could report a clean run.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|---|---|---|---|
| git diff 48b8f3ee c274cb58 and git diff --check | Five changed files including prior review | Now | 0, no product, measurement, catalogue or budget changes |
| python3 -B -m unittest on Tree.test_full_scan_reports_every_hit_in_index_order | Python 3.12.3 on Linux, temporary Git repository | Now | 0, seven ordered refusals over 21 files matched serial output |
| Python unittest selection of Prefix, Grammars, Mpeg2, Negations and two staged provenance cases | Reviewed tests, including missing inventory and spaced path | Now | 0, 32 passed |
| Python in-memory inventory replay against main with a delayed first file | 25 files in four chunks, 18 mentions, one dependency and one unreadable input | Now | Harness 0, serial and parallel each returned 1 with identical output. Empty and clean returned 0, unreadable alone returned 1 |
| Python worker failure injection at file 10 | Same snapshot, one raised error and one abrupt exit with code 13 | Now | Harness 0, RuntimeError and BrokenProcessPool propagated respectively. Neither printed success |
| guard-opt2.log and census-opt2.log | Author's full provenance scan and deep guard census | Prior | 4116 files clean and 2143 refusal sites claimed. The census records coverage limits |

## Defects

None observed.

## Smells

None observed.

## Nitpicks

None observed.

## Verified clean

The parent still collects inventory and text before mapping. Both paths
use unchanged check_text rules. Staged mode reads index blobs serially.
The full scan retains input order through map and exhausts results before
printing the verdict. Multiple findings per file survive flattening.
Unreadable inputs stay ahead of per-file reports. The 637 second limit
and all refusal controls remain in place.

AC1 through AC6 retain the evidence and limits in passes 2 through 4.
The delta preserves the profiler, packaged and trial workloads, shared
step timing, Cornerstone geometry checks, loading indicator observations,
output and recovery tests, cache bound and worker memory measurements.

## Limitations and handoff

I did not time the full floor or repeat browser measurements. An uncaught
worker failure gives a nonzero exit and a traceback. The author owns
staging, verification on the resulting tree and demonstration that the
complete floor now fits the unchanged time budget.
