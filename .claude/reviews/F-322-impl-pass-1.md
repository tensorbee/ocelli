# F-322 review, pass 1

**Reviewed**: working tree snapshot f8d29a1e795046330323482a2a697df305ba7263
against 106d86c2dd7f5ee63ccbe5b728f846cc433c5210. No unstaged paths
at intake. This report is outside the reviewed tree.

**Author / reviewer**: Codex root / independent Codex review agent.
The reviewer wrote no implementation or design changes.

**Result**: 2 defects, 0 smells, 0 nitpicks

## Acceptance challenged

AC3 and AC4 need to include time spent awaiting admission. AC5 inherits
F-301 AC4, which forbids a superseded frame publishing. I combined a slow
prefetch join with a different outstanding demand in the same epoch.
I also challenged the reported matching viewport with mismatched inputs.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|---|---|---|---|
| Vitest stack-view.test.ts, filter review F301 | Temporary git archive of the reviewed tree, controlled worker messages | Now, Node 24 on Linux | 1, superseded readback became the map |
| Node ESM measure and summarize | Reviewed trial module, delayed join below | Now | 0, incorrectly printed pass true |
| Node ESM replay of compareViewport and independent count, step sequence and latency checks | Synthetic pinned, same4 and native4 under target/f322, trial 966ff9d8 | Now | 0, 18 pairs including the original runs, source width, first landmark x and VOI centre mutations all refused at DPR 1 |
| Packaged bench and release profile | Author records before.log, profile.log and after.json | Prior | Original cold census failed, final bench exited 0 with minimum 29.9 fps, maximum median p95 19.7 ms, peak 131072 bytes and zero growth |
| Browser stack, DPR, DPR change, benchmark browser controls, dev WASM boundary and CPU canvas | Author risk.status | Prior | 0 for each |

## Defects

### D1, an outstanding demand remains live during a prefetch join

**Where**: packages/core/src/stack-view.ts lines 997 to 1008 and 1289,
packages/core/src/stack-render.worker.ts lines 680 to 700.

**What**: Start prefetch 4, wait for dispatch, show 2, wait for dispatch,
then show 4. The caller receives superseded for 2, but the worker has
seen only bind, stack and request 2. While 4 is pending the generation
for 2 is still live. Its arrival can publish 2, and takeReadback installs
the map before checking any waiter.

**Why it is wrong**: F-301 AC4 requires superseded calls never to publish.
F-322 preserves the stack contract and displayed state. The worker checks
the latest live intent before selecting and publishing.

**Evidence**: The added temporary test let the earlier demand reply only
if its generation was still current. A late frame with 17 columns set
pixelMap to a 17-column map while the newer call waited. The expected
map was null. The existing simultaneous-show test does not wait for
the first dispatch.

**Scope and regression**: The new join extends this window across a
network or decode wait. Invalidate the prior worker demand before the
wait, preserve the prefetch, then check both late-frame refusal and
successful completion of 4 without a repeated fetch. Also test a
refused admission and retry.

### D2, latency qualification excludes waiting for a prefetch

**Where**: tools/bench/src/stack_trial.mjs lines 24 to 33, 142 to 146 and 505.

**What**: The scored timer starts on a worker post, after the public show
can have waited on a matching prefetch. The shared step interval includes
this delay but its p95 cannot fail the qualification.

**Why it is wrong**: The F-322 plan requires show through presentation
within 33.4 ms at p95. A slow admission can consume that budget before
the worker post. The same timing risk applies to a resident miss followed
by a replacement request.

**Evidence**: For 300 ordered synthetic steps, make every eighteenth
step starting with the first take 42 ms and the others 32 ms. Set advanced
to the preceding completion and start to five ms before completion.
Three copies of that measured view give 30 fps, p95 5, stepP95 42 and
pass true.

**Scope and regression**: Gate the full interval as well or capture the
actual public call. Keep a delayed join negative test and a valid control.
The current observations already satisfy the stronger interval bound.

## Smells

None.

## Nitpicks

None.

## Verified clean

Replay of the two candidate batches covered 28867 timed presentations
across both engines, with complete cold counts, no skipped step, no
recorded spinner or image overlay and no timed Ocelli resident miss.
The worst individual Ocelli p95 was 17.4 ms from post and 19.6 ms from
step. Minimum Ocelli count was 300. DPR 2 opening hashes matched the
original Ocelli app. Equal-grid comparisons recorded a maximum channel
difference of one from legacy. CPU and memory losses remain disclosed.

The unmasked nearest path uses the existing preset and centre rules.
Linear and masked sampling keep their original path. The full-buffer
exchange follows a successful draw and reduced draws keep their own
prefix. The guide and folder viewer help retain the separate app,
library and viewer scopes.

## Limitations and handoff

Browser and GPU resources belonged to the author. I replayed raw records
and used controlled worker messages without claiming a new browser run.
I did not run the oracle, feature gate or sprint verification. The author
owns both repairs, their regression controls and affected fresh evidence.
A new independent pass must review the repaired tree.
