# F-322 review, pass 2

**Reviewed**: 106d86c2dd7f5ee63ccbe5b728f846cc433c5210 through staged
tree 6b05204b417c700348c77f8f0cb2c33a5a330557. Index and working tree
matched the snapshot before this report.

**Author / reviewer**: Codex root / independent Codex review agent.
The reviewer wrote the prior review and temporary tests, with no role in
authoring the repaired implementation.

**Result**: 0 defects, 0 smells, 0 nitpicks

## Acceptance challenged

D1 is closed. The main thread retires the outstanding demand before
waiting on the matching prefetch. The worker preserves the generation
fence, refuses a late demand and still accepts the prefetched frame.
I also refused cache admission after supersession and verified that the
replacement demand resolved shown at index 4.

D2 is closed. AC3 and AC4 now check the shared step p95 alongside the
worker p95. The original delayed-join control correctly failed with
30 fps and worker p95 of 5 ms. I challenged the same threshold with
shorter waits and independently checked every recorded presentation
step in both candidate batches.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|---|---|---|---|
| Vitest on stack-view and stack-render.worker with one worker | Temporary archive of reviewed tree, prefetch, supersession, stale, newest request and idle decoder cases, plus two reviewer cases | Now on Linux with Node 24 | 0, 42 passed, 112 outside the filter |
| Vitest superseding a demand test | Temporary worker changed supersede to leave demand live, then restored | Now | 1, missing stale reply. Restored test exited 0 |
| node --test tools/bench/tests/stack_trial_test.mjs | Reviewed trial controls | Now | 0 |
| Node ESM replay of 300 sequential steps with every eighteenth step delayed, starting at step one | Worker time 5 ms. Other steps 32 ms | Now | 0, 42 ms failed qualification, 33.4 and 32 passed |
| Node ESM geometry and timing replay | Trial 966ff9d8, original1, pinned, same6 and native6, 48 raw runs | Now | 0, candidate batches totalled 28865 timed completions with neither skipped steps nor observed loading indicators |
| Node ESM single-view replay and Python median check | one7 and one7native, 36 runs with three actions each | Now | 0, 108 actions checked, matched dimensions, residency and coordinate landmarks. Rounded negative zero in an RSS change is printed as zero |
| Release profiler, packaged bench and browser checks | Author profile.log, after6.json, stack6.log and risk.status | Prior | AC1 profile and AC2 bench passed. AC5 browser, CPU canvas, boundary and oracle checks passed. AC6 cache peak 131072 bytes, worker growth zero |

## Defects

None remaining from pass 1. No new defects observed.

## Smells

None.

## Nitpicks

None.

## Verified clean

F-301 AC4 and the joined prefetch now compose across a late demand and
a rejected cache admission. A successful concurrent prefetch still draws
only on show. Idle decoder reuse respects URL affinity and allows the
second decoder to participate in prefetch. Idle is scoped to the view.

Every recorded candidate trial Ocelli panel had at least 300 presentations
in ten seconds. The largest individual worker and shared step p95 values
were 17.3 and 19.5 ms. Same-DPR opening hashes matched their own original
engine in both batches. The replay rejected a changed source width,
a one-pixel landmark displacement and a changed window centre. The single
actions matched legacy window, inversion and both coordinate directions
after settling. The sample tables preserve the CPU, memory and pacing
limitations. The folder viewer help describes unchanged controls.

## Limitations and handoff

No live GPU or browser run by this reviewer. Browser observations were
replayed from the author's synthetic records. The worker challenge used
controlled messages, and DOM insertions do not count composited frames.
The passing implementation review applies only to the named tree.
The author owns staging this report, feature verification, completion
records and subsequent sprint verification.
