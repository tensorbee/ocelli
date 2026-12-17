# F-322 review, pass 4

**Reviewed**: 106d86c2dd7f5ee63ccbe5b728f846cc433c5210 through staged
tree 48b8f3ee6eb5409056aa5f730f0f61db863f74de. Index and working tree
matched before this report. Delta from pass 3 at
9c4e772d352b33af3d104df7c94b6b8470366d78.

**Author / reviewer**: Codex root / independent Codex review agent.
I wrote the prior review record. I had no role in authoring the sample
reader, cycle script, summary, plan amendment or product documentation.

**Result**: 0 defects, 0 smells, 0 nitpicks

## Acceptance challenged

The word reader must clear the previous samples, retain the byte mirror
and decode each complete little-endian float once. A malformed length
must leave no decoded prefix. I traced both exits and replayed draws,
stale source rejection and cache release. For the two cycle modes I
checked refusal of an existing output directory, replayed measurements
and inspected the separation of original, candidate and legacy batches.
A missing process must leave the RSS observation available. An unrecorded
loading indicator count must remain distinct from an observed zero.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|---|---|---|---|
| git diff 9c4e772d 48b8f3ee and git diff --check 106d86c2 48b8f3ee | Reviewed delta and full range | Now | 0, only session.rs changed on the product path since pass 3 |
| bash -n tools/bench/stack-cycle.sh and two refusal calls | Unknown mode and an existing iteration12 directory | Now | Syntax 0, refusals 2 and 1 before launch |
| node --test tools/bench/tests/stack_trial_test.mjs | Node 24, including unavailable CPU and empty inputs | Now | 0 |
| node tools/bench/src/stack_summary.mjs with cmp | iteration8 through iteration11 single, iteration12 full with original1 and pinned | Now | Both commands exited 0 for each batch. Four sets of 18 and one set of 96 data rows matched byte for byte |
| Node replay of measure, both windows and panels | iteration12 cine1 and cine2 against the two pinned originals | Now | 0, 28855 timed completions across both engines. No skips or loading indicator insertions. Opening hashes matched the original for each engine |
| ocelli_wasm-b8d1db4488c4a6ca with one test thread | Binary named by iteration12/session.log, committed draw, RGB inversion, stale source and release while displayed | Now | 0, all four passed |
| Cycle status, session.log, packaged/run.json and rechecks | Author iteration12 release and test runs | Prior | Ten listed steps exited 0, including 115 session tests. First benchbrowser failed the release receipt check, benchbrowser2 passed |

## Defects

None observed.

## Smells

None observed.

## Nitpicks

None observed.

## Verified clean

AC1 retains the initial raster, copy and blit measurements. AC2 has a
lowest packaged per-view median of 29.9 fps and maximum median p95 of
19.5 ms. AC3 and AC4 retain the paired trial and shared step checks.
The largest individual Ocelli trial p95 values were 18.4 ms for worker
time and 20.5 ms for the shared step. All 24 new paired trials had a
complete cold census. The old failed cold census is visible in the CSV
and absent DPR 2 baseline measurements of gaps and indicators stay blank.

AC5 retains the geometry and presentation checks reviewed in pass 2 and
the exact output checks reviewed in pass 3. No thresholds changed.
The iteration12 overlay offset was 6.32 device pixels during drag and
zero settled. AC6 recorded 131072 cache bytes at peak and 2031616
worker bytes after both 100 and 200 shows. Equal-resolution CT Next
improved in both short word-reader runs and the full run. The tables
still disclose higher playback CPU and RSS than Cornerstone.

## Limitations and handoff

The author ran the browser and release builds. I used recorded synthetic
inputs and the existing test binary. The final summary revision was
replayed separately as summary-all.csv after the ten logged steps.
The short replay file stored in iteration12 matches iteration10 inputs.
DOM insertions cannot establish compositor smoothness. The author owns
staging and verification of the resulting tree, including remaining
sprint gates.
