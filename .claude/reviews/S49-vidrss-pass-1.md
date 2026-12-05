S49 vidrss pass 1: 2 defects, 3 smells, 3 nitpicks.

Reviewed commit d000de4a on work/s49-vidrss-glm, `git diff HEAD^ HEAD`, touching
tools/bench/src/video_playback_rss.mjs and tools/bench/tests/video_playback_rss_test.mjs.

## Defects

D1. A child that has exited but is not yet reaped still fails the run. On macOS,
`ps -o pid=,rss= -p` reports such a pid with RSS 0 and exit code 0. Line 22's
`bytes <= 0` check still throws "invalid process value", and the catch turns
that into "video RSS collection failed". It is the same event the fix targets,
seen a few milliseconds earlier. Evidence from this host:
- A forked and unreaped child prints `62178      0 Z` with ps exit 0. Once it is
  reaped, the row is gone and ps still exits 0. When every pid is gone, ps exits 1.
- A scratch harness ran the patched `startVideoRss` with the real
  `processInventory` and the real `ps` against headless Google Chrome stable,
  closing and reopening contexts for 20 s (rev-vidrss/live.mjs). It failed on
  every run, 4 of 4. Instrumented, the refusal is `parseVideoRss` on rows
  `["71097 0","71098 0","71099 0"]`, and a ps taken right afterwards finds those
  pids gone (exit 1). So these are exiting processes, not survivors.
Fix: treat a row whose RSS is 0 as an exited pid, the same as an absent row,
and add a unit row for it that turns red under its mutation.

D2. Under the real configuration the "root browser process gone" refusal can
never fire. Both callers (runners/viewer_video_playback.mjs:245 with
`server.pid`, and comparison_video.mjs:499 with `actor.server?.pid`) put the
viewer server's pid in the owned set. That process outlives Chrome, so
`missing.length === pids.size` cannot hold while it lives. Without a native pid,
an all-gone family makes the real ps exit 1, so the read throws before line 62
runs. Only an injected reader reaches the check, and its unit row models ps
returning empty stdout with exit 0, which the implementer's own measurement
shows does not happen.
The effect: if the Chrome root dies, the next read counts the server plus any
lingering children as a valid low sample. If stop() lands during that read
(line 63 breaks without a failure) or during the following wait, the run
returns success instead of failing by name. The comment at lines 56-61 says
otherwise.
Fix: `processInventory` already finds `root` (comparison_run.mjs:180). Expose it
to the collector, and refuse any sample whose read lacks the root pid, whatever
else survives.

## Smells

S1. The cause is inferred, not confirmed. The batch record shows only the
collapsed message at stop(). That message covers an omitted pid, an RSS-0 row
(D1), an inventory failure (CDP getProcessInfo, or `ps -A`) and a read failure
alike. Load was 10 with 1.5 GB free memory (run.json conditions). The
implementer showed that ps omits a reaped pid with exit 0, which is a real
mechanism, but never showed it was the failing path. D1 shows a second path
that is at least as frequent under churn. To confirm: run a scratch copy of
the collector that logs the internal error message locally, never into a record,
then rerun the subject's hd clip, or use the rev-vidrss/live.mjs harness to
count both paths.

S2. The fix was never exercised live. `npm run test:video:folder` does not
import video_playback_rss.mjs (only tools/bench src, tests and package.json
reference it), so the self-test says nothing about this change. The harness in
D1 is the minimal live check and it goes red.

S3. "no owned process at all is refused before any read" stays green when the
`!pids.size` guard is removed (mutation M4 below). The row passes through the
nativePid check and the read's own throw, and it never asserts "before any
read". The implementer's report acknowledges this.

## Nitpicks

N1. The `bytes <= 0` branch has no unit row (mutation M8 is green). It was
there before this commit, but D1 makes it load-bearing.

N2. The `read fails outright` row stays green when read errors are swallowed
into empty output (M5), because empty output becomes "family gone". The
behaviour is the same, but the row does not isolate the read-failure path.

N3. The parseVideoRss doc still opens "A complete owned-process reading", which
is no longer true.

## Checked and fine

- No disclosure. Every internal throw, including the new message, is collapsed
  by the bare catch into the fixed "video RSS collection failed". No subprocess
  arguments or stderr reach a record.
- An inventory failure, an invalid or empty inventory, a missing native pid in
  the inventory, a ps that exits non-zero, an unknown or duplicate pid, and a
  malformed row all still fail the run.
- Zero survivors never counts as a reading in the real paths. ps exits 1, which
  throws, and the injected empty path is refused. The gap is D2: zero
  *browser* survivors with the server alive.
- The peak's meaning, for genuinely exited children. A pid absent from ps has
  no resident memory left to count, so the survivors' total is the family's true
  RSS at read time. Skipping it cannot lower `sampled_peak_bytes` below what the
  family held. A low sample cannot raise a max, and a skipped pid's memory has
  already been released, not missed. The only misstatement risk is D2's
  server-only sample, which is low, so it cannot inflate the peak either. Its
  harm is a run that should fail and passes.

## Mutations (scratch copy, rev-vidrss/m, 8 rows)

| # | Mutation | Result |
|---|---|---|
| M1 | any missing pid fails | 1 red |
| M2 | family-gone check disabled | 1 red |
| M3 | missing always empty | 2 red |
| M4 | empty inventory accepted | green (S3) |
| M5 | read errors swallowed to "" | green (N2) |
| M6 | inventory error breaks cleanly | 1 red |
| M7 | failure ignored when samples exist | 3 red |
| M8 | RSS 0 accepted | green (N1) |

## Runs

| Command | Exit |
|---|---|
| tools/bench `npm test` (538 tests, 532 pass, 6 skipped) | 0 |
| python3 scripts/bench_check.py | 0 |
| npm run lint | 0 |
| npx tsc --build --force | 0 |
| python3 scripts/prose_check.py | 0 |
| bin/ocelli.sh wasm-video, wasm-mpeg2, core build, release viewer | 0 |
| npm run test:video:folder (full, real corpus and fixtures) | 1 |

The self-test fails at `twoCellsAndLateCopy` (video.mjs:454): it times out after
60 s waiting for folderRetarget, after every codec case painted. That is the
same place the implementer recorded, including on the branch with the change
stashed. It does not touch the collector (S2). No figure, baseline, ledger or
--accept was written. There is no target/ at the worktree root. The live
harness's browsers closed. The headless-shell processes still present belong to
another worktree's winstep run and were left alone.
