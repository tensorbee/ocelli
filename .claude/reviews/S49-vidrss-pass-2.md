# S49 video RSS collector review, pass 2

**Reviewed** 2effdc9dc43a423020c6a328f241d1678494029e against S49-vidrss-pass-1.md.

**Reviewer** Codex coordinator, independent of the collector author.

**Result** 2 defects, 0 smells, 0 nitpicks.

## Verified clean

The production runner and comparison caller each obtain the browser root from CDP and supply it to the collector. An exited child can be omitted or show zero RSS without a failed sample. A root whose row is missing or zero still fails the run, even after stop has been requested and the local viewer survives. The empty-inventory row asserts that its reader never executes.

The three focused Node files passed all 28 tests. A 15-second real macOS Chrome control opened and closed 183 synthetic tabs with one separately owned native process in scope. The collector reported 182 samples from 183 reads, including 30 zero-RSS rows and four omitted rows. This was a functional control without a performance figure.

## D1. A repeated PID can pass when its first row has zero RSS

`tools/bench/src/video_playback_rss.mjs` tests for duplicate PIDs in the map of positive readings. The zero branch continues before inserting the PID. With expected PIDs 1 and 2, the input `1 0\n1 100\n2 200\n` returned two positive values and no missing PID. Two zero rows for PID 1 also passed. The parser contract requires one row per PID. Detect a repeated PID before classifying it as exited and pin both input orders.

## D2. The existing guard probe rejects the new parser contract

`scripts/guards/catalogue.py` expects the parser to return a bare Map and expects a missing child to throw. The current parser returns values and missing PIDs, and the approved recovery behavior accepts a sample with exited children when the browser root survives. The real `guard_probe.py` run targeted at `bench.video-rss.row` and `bench.video-rss.omitted-process` exited 1 because the healthy unmutated control failed. A direct call also confirmed that the old omitted-process stimulus returns a partial result.

The existing guard needs an operator-approved update to follow the new contract and keep a refusal control for a missing browser root alongside malformed, unknown and repeated inputs. The gate was outside the authorized edit set for this review.

## Handoff

F-241 AC24 still needs the actual idle-host acquisition after the instrument passes review and verification. The functional churn control proves the recovery paths can run on this host.
