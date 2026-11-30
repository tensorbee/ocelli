F-246 slice C pass 8: 1 defects, 1 smells, 1 nitpicks.

# F-246 slice C, independent review, pass 8

Commit 1ef33315, fix round 7, read as `git diff HEAD^ HEAD` against
.claude/reviews/F-246-sliceC-pass-7.md and "Lead rulings after slice C
review pass 7" at the end of .claude/plans/F-246-design.md. Review only.
No tracked file was changed apart from this report.

Measurements come from a scratch probe in rev-f246c-p8 built on the suite's
own fixture: the same four-image 32 by 32 ramp series, the 2 by 2 layout,
cell 0 at Linear, zoomed to 6456 square at ratio 1. The probe does not
intercept `/preview`, so an abort reaches the server the way it does in a
real browser. It wraps `window.fetch` and records the dispatch order, the
reply time and each request's outcome. Every scenario starts with the
render gate idle. For the comparison, page.html was replaced by
`git show HEAD^:examples/folder-viewer/src/page.html`, the release viewer
was rebuilt and the probe run again, and the file was then restored with
`git checkout -- examples/folder-viewer/src/page.html`.

## Pass 7 findings

| Finding | State | Evidence |
|---|---|---|
| D1 | Closed for a single change, regressed for a second one | Below, and D1 of this pass |
| S1 | Closed apart from one loop | N1 of this pass |
| N1 | Closed | page.html:9591-9598 says the key is re-derived at the reply and reads the page-wide overlay flag |
| N2 | Closed | interpolation.mjs:1560-1563 names the pump's re-ask or the cached paint |

### D1 measured

Time from the action until the painted key matches the state's key. The
old code is HEAD^, the new code is HEAD.

| Scenario at 6456 square | HEAD^ | HEAD |
|---|---|---|
| Invert, gate idle | 10.7 s, a neighbour served first | 5.5 s, the visible draw sent and served first |
| ArrowDown after that, gate idle | 17.1 s | 0.08 s (cached) and 5.7 s (miss) over two runs |
| Window change (`chooseWindow` override) | trial first, neighbours after the reply | the same: the trial reply at 7.5 s, neighbours sent at 7.6 s |
| Invert ten times, gate idle each time | | visible sent first and served first 10 of 10, 5.5 to 5.9 s |
| Invert, then invert again 800 ms later | 21.5 s | 32.3 s |
| Invert, then ArrowDown 800 ms later | 17.9 s | 27.4 s and 26.5 s over two runs |

At ratio 1, which the brief asks about, the probe found no slowdown. Nearest
and Linear-at-fit scroll steps paint from the cache in 2 to 7 ms on both
trees. A scroll made 40 ms after a window change, which lands on a neighbour
whose prefetch is still on the wire, painted in 85 to 108 ms on both trees
over twelve tries each (mean 93 ms on HEAD, 97 ms on HEAD^). The prefetch
still runs: every scenario above shows the neighbours sent right after the
visible request.

### Mutations

- M1, `schedulePrefetch(vp)` put back in `showIndex` before the hit (the
  HEAD^ order): red, "the visible draw's request is the first the server
  receives". The new row catches the regression it was written for.
- M2, `postPreview` calls `sent()` and then waits 50 ms before dispatching:
  green, and the probe under M2 still showed the visible request sent first.
  Even with that delay the neighbours reach the wire later, so this
  mutation does not discriminate. It is recorded so that nobody reads the
  green as a gap in the row.

## Defects

**D1. At a large Linear extent, a second change made while the first
change's neighbours are still on the wire now paints 9 to 11 s later than
before. The round removed the prefetch abort and made the visible draw join
a prefetch whose reply is then discarded.**

The round made two changes the ruling did not ask for, and each one costs
time:

1. page.html:7947-7960. `schedulePrefetch` no longer aborts the previous
   schedule. serve.rs polls `peer_open` while a request waits for the grey
   cap (serve.rs:1858-1874), so in a browser an aborted request that is
   still queued leaves the queue. HEAD^ relied on that. Without the abort
   the stale neighbour renders stay queued ahead of the new draw. Probe,
   invert then invert again 800 ms later on HEAD: the first press's three
   neighbours are served at 10.8, 16.1 and 21.5 s, the second press's
   visible draw at 32.1 s. On HEAD^ those three were aborted at 833 ms and
   the draw landed at 21.4 s.
2. page.html:7973-7990. The prefetch now joins `inflight`, so a scroll onto
   a neighbour whose prefetch is on the wire awaits that job. The job was
   built with `view: vp` while the viewport was on the previous image, and
   requestGrey's `superseded` check at page.html:7888 compares
   `vp.viewIndex` with the index captured at its send. After the scroll the
   two differ, so the reply for exactly the frame now wanted is thrown away
   as an AbortError, and the pump asks again (page.html:6872-6884). Probe,
   invert then ArrowDown 800 ms later on HEAD: the joined prefetch for image
   2 is answered at 21.8 s and dropped, the re-ask goes out at 21.8 s and
   lands at 27.2 s. The same frame was rendered twice.

The round also changes what the cache holds. A stale schedule's reply now
passes the guard at page.html:7980, because its signal is never aborted and
neither the generation nor the view index changed. So greys under keys the
viewport no longer names are remembered, where HEAD^ discarded them. At
this extent one grey is 41.7 MB against the 64 MB `CACHE_BYTE_BUDGET`
(page.html:1203). Each stale arrival therefore evicts the whole cache,
including the grey the reader is looking at.

Nothing in the suite covers this. Each row starts with `waitGateIdle`,
which drains exactly the queue this defect lives in. Those drains are also
why the suite now takes 184 s here, against pass 7's 100 s.

A reader who presses invert twice, or inverts and then scrolls, at a high
zoom waits about 27 to 32 s for a frame that HEAD^ drew in 18 to 21 s.

Fix: keep the draw-first order and put back the abort of the previous
schedule's requests when a new schedule starts. Do not let a visible draw
join a prefetch unless that prefetch's reply survives the viewport moving.
One way is to build the prefetch request without the viewport's
`superseded` guard, since its key already names the state it drew. The
other is to keep prefetch jobs out of `inflight`. Also skip any neighbour
whose display grey cannot fit in the budget next to the visible one: at
this extent the speculative renders can never be held together, so they
only delay the next change. Add a row that makes the second change while
the first change's neighbours are queued, with no `waitGateIdle` between
the two, and asserts that the second draw lands within one render of being
sent.

## Smells

**S1. The comment that justifies removing the abort states two things the
code and the probe do not bear out.**

page.html:7947-7953 says that an aborted request's reply holds its grey
bytes at the write for over thirty seconds, and that "the gate serves the
requests first come". Without route interception, the HEAD^ run with
aborts showed no such hold: the visible draw landed two renders after the
abort, at 21.4 s. A request takes its place in the gate's queue only after
its decode (serve.rs:1744 and 1837), not on arrival. In the HEAD probe, the
second press's visible draw and a neighbour were sent together at 833 ms,
and the neighbour was served first, at 26.8 s against 32.1 s. Playwright's
`route.fetch` does not cancel on a client abort, which is a likely source
of the thirty-second reading. A later change that trusts this comment will
keep the abort out.

Fix: with D1's fix the comment goes. If any of it stays, state only what
was measured, and under which harness.

## Nitpicks

**N1. One of the four waits still allows 30 s, and its comment calls that
the suite's display-wait margin.**

interpolation.mjs:1564 still polls 300 times, while its comment at
:1560-1563 calls the ceiling "the suite's display-wait margin". The three
sibling loops at :1645, :1725 and :1831, and the comments above them, give
that margin as twenty seconds over 200 polls. Fix: make it 200, or say why
this one needs 30 s.

## Checks

All runs used `CARGO_TARGET_DIR=.../target-f246c`:

- `cargo test -p ocelli-folder-viewer`: 643 passed, 0 failed.
- `npx vitest run examples/folder-viewer`: 603 of 603 in 9 files.
- `npm run lint`: clean. `npx tsc --build --force`: clean.
- `interpolation.mjs` with the release viewer: green, 32 cases, 184 s.
- `view-tools.mjs`: green.
- `python3 scripts/prose_check.py`: clean over 2122 files.
- The duplicate declaration scan of page.html: clean.
- The `target/` that the vitest run left at the worktree root was removed.
  The release viewer in target-f246c was rebuilt from HEAD after the last
  mutation.

Verdict: not clean. The pass 7 finding is fixed as ruled: from an idle gate
the visible draw is sent first and answered first, 10 of 10, in one render,
and scrolling at ratio 1 is unchanged. But the round also removed the
prefetch abort and joined prefetches into `inflight`. Together those make a
second change during a zoomed prefetch 9 to 11 s slower than HEAD^, and the
suite's gate drains hide it.
