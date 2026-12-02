F-246 slice C pass 9: 1 defects, 1 smells, 1 nitpicks.

# F-246 slice C, independent review, pass 9

Commit 2fe1d436, fix round 8, read as `git diff HEAD^ HEAD` against
.claude/reviews/F-246-sliceC-pass-8.md and "Lead rulings after slice C
review pass 8" at the end of .claude/plans/F-246-design.md. Review only.
No tracked file was changed apart from this report.

Measurements come from a scratch probe in rev-f246c-p9, built on pass 8's
probe and the suite's own fixture: the four-image 32 by 32 ramp series, the
2 by 2 layout, cell 0 at Linear, zoomed by `zoomAt` twice to 6456 square at
ratio 1. The probe does not intercept `/preview`. It wraps `window.fetch`
and records dispatch, reply and outcome per request. Three release viewers
were built and copied to scratch: HEAD, pass 8's tree (1ef33315) and pass
7's tree (05ba058c, the commit before 1ef33315). Each was built by writing
that commit's page.html into the worktree, and the file was restored with
`git checkout -- examples/folder-viewer/src/page.html` afterwards.

## Pass 8 findings

| Finding | State | Evidence |
|---|---|---|
| D1 | Closed where the drawn grey is in the cache, open where it is not | Measured below, and D1 of this pass |
| S1 | Closed | The comment that justified removing the abort is gone. The new comment at page.html:7962-7967 matches serve.rs:1863-1879 |
| N1 | Closed | interpolation.mjs:1564-1569 polls 200 times and names the twenty second margin |

### D1 measured

Time from the second action to the paint whose key matches the state.

| Scenario at 6456 square | Pass 7 tree | Pass 8 tree | HEAD |
|---|---|---|---|
| Invert, gate idle | 10.8 s | 5.5 s | 5.6 s |
| Invert, then ArrowDown 800 ms after the invert | 15.0 s | 25.8 s | 9.9 s |
| Invert, then invert 800 ms after the first paint | 10.5 s | 14.9 s | 5.3 s |
| Invert ten times from an idle gate, HEAD only | | | visible sent first and served first 10 of 10, 5.4 to 5.5 s |

Invert twice 800 ms apart is not a useful row on any tree: the second press
returns to the painted key, so HEAD paints it at once (84 ms) once the first
draw is aborted.

Ratio 1: Nearest and Linear-at-fit scroll steps paint in 2 to 7 ms on all
three trees, one 67 ms outlier on pass 7's tree. A burst of three steps
paints in 20 to 29 ms on all three. After three Linear-at-fit steps the
cache holds both the image scrolled from and the one shown, 9 keys and
1 MB on all three trees, and the scroll back paints from it in 2 ms.

### Other checks

- `cargo test -p ocelli-folder-viewer` three times: all three green, every
  binary's result line `ok`, 0 failed. The unnamed lib failure the
  implementer saw did not recur.
- `npx vitest run examples/folder-viewer`: 603 of 603 in 9 files.
- `npm run lint`: clean. `npx tsc --build --force`: clean.
- `interpolation.mjs` on HEAD's release viewer: six runs, five green at
  127 to 137 s, one red (N1). On pass 8's tree three runs, all red at the
  new assertion at interpolation.mjs:1750, as the ruling asks.
- `view-tools.mjs`: green.
- `python3 scripts/prose_check.py`: clean over 2123 files.
- The duplicate declaration scan of page.html: clean.
- The `target/` that vitest left at the worktree root was removed. The
  release viewer in target-f246c was rebuilt from HEAD after the last
  mutation and matches the HEAD copy byte for byte. Every viewer the probes
  started was stopped by its PID.

### Mutations

- MA, the abort removed from `schedulePrefetch`, the pass 8 form
  `if (vp.prefetchAbort.signal.aborted) vp.prefetchAbort = new AbortController();`
  put back: vitest 603 of 603 green, `interpolation.mjs` green, the
  pass8-two-changes row at 5.85 s for both changes. See S1.
- Pass 8's tree as the mutation for the budget rule: red three of three at
  "the zoomed state change asks for the drawn image alone". The budget rule
  is pinned.

## Defects

**D1. The budget rule reads whether the drawn grey is in the cache, not how
big the drawn grey is. At the zoom-in itself the drawn grey is the small fit
one, so the neighbours are prefetched. Their arrival evicts the drawn grey,
and from then on every change prefetches all three neighbours.**

page.html:7983 skips a neighbour when
`greyBytes(cache.get(vp.paintedKey)) + greyLen > CACHE_BYTE_BUDGET`. That
estimate fails in two states a reader reaches without trying:

1. The change that reaches the large extent. `pumpMain` calls
   `schedulePrefetch` from the send hook (page.html:6848), while
   `paintedKey` still names the fit grey, 404 square, well under a MB. So
   the 6456 square neighbours pass the check. Probe on HEAD, three zoom-ins
   from fit: the visible draw and two neighbours at 6456 are sent every
   time. In two runs the visible draw was served first and painted at
   5.5 s. In one run it was served last, at 17.8 s, behind both neighbours.
   Pass 7's tree sent only the visible draw in both of its runs and painted
   at 5.5 s.
2. Every change after that. Each neighbour reply is 41.7 MB against the
   64 MB budget, so `rememberGrey` (page.html:7684) evicts the drawn grey
   when a neighbour lands. In both repeat zoom-in runs the cache ended up
   holding one neighbour and not the drawn image. `cache.get(vp.paintedKey)`
   is then undefined, `greyBytes` returns 0, and the check passes for every
   neighbour. The order probe on HEAD sent the visible draw plus three
   neighbours on all ten inverts. In a second probe the painted grey was
   missing from the cache before every change (`cache.has(paintedKey)`
   false three of three). There, invert then ArrowDown 800 ms later painted
   the scroll in 15.5 s, 15.5 s and 15.5 s. In all three, a neighbour sent
   in the same millisecond as the visible draw was served first, at 10.8 s,
   with the visible draw at 16.2 s. HEAD's own row, where the drawn grey
   happens to be cached, gives 9.9 s for the same change. Pass 7's tree gave
   15.2 s, 9.9 s and 9.9 s.

So at a high zoom, a reader who zooms in and then works through the
series pays the neighbour renders the ruling meant to stop. The scroll that
lands while they are queued waits about three renders, not two. The cache
also never holds the frame being read, so scrolling back is always a miss.
The suite stays green because its rows reach the zoom with the drawn grey
still resident.

Fix: size the drawn side from the request the visible draw names, not from
the cache. For example, compute the length from
`displayRequestFor(currentImage(vp), vp)` (else the source extent) the same
way `greyLen` is computed, and skip when that length plus `greyLen` exceeds
`CACHE_BYTE_BUDGET`. Add a browser row that zooms from fit with `zoomAt`
and asserts that the zoom-in change sends one display request, and that
the change after it also sends one.

## Smells

**S1. The new row cannot see the abort, the inflight change or the
stale-key guard, but its comments say it does.**

With the budget rule in force at 6456, no neighbour is ever sent in the
row, so nothing is queued for an abort to remove and no prefetch exists for
a scroll to join. The second change is also made 800 ms after the first
paint, with the gate already idle, so in effect it is a drained row. Its
second change measured 5.8 s against the first change's 5.9 s. Mutation MA
removes the abort and stays green in the suite and in vitest. The comments
at interpolation.mjs:1784-1787 say the bound is "never by the stale
neighbour renders a schedule without the abort leaves queued". The comment
at :1831-1836 describes a tree "whose prefetch joins the inflight map". The
comment at :1806-1809 says the second change lands where "the first
change's neighbour renders would still be queued". None of those states can
occur in this row. The ruling's S1 says no comment claims an ordering the
code does not show, and a later change that removes the abort again would
pass this suite.

Fix: pin the three behaviours in page-video.test.ts beside the existing
`schedulePrefetch` rows (page-video.test.ts:436-447). A second call aborts
the first call's signal. `inflight` is unchanged after a call. A reply that
resolves after a replacement schedule never reaches `rememberGrey`. Reword
the three comments to say what the row does show: each change at this
extent asks for the drawn image alone and paints within one render.

## Nitpicks

**N1. One of six HEAD runs of interpolation.mjs failed at the resize leg's
`waitBacking`, cause not found.**

interpolation.mjs:1037, 30 s into the first run: "page.waitForFunction:
Timeout 20000ms exceeded" waiting for the canvas to take the smaller fit
extent after `setViewportSize(900, 640)`. The next five HEAD runs passed
it, and so did the three runs on pass 8's tree. Nothing in this round
changes that leg, but the leg runs right after the cap refusal rows and the
pump's re-ask, which this slice has changed. A later run that fails here
should not be read as new. Fix: on a timeout, log the canvas size, the
wanted size, `mainBusy` and `owedDraw`, so the next failure names its
state.

Verdict: not clean. The abort is back, prefetch stays out of `inflight`, a
replaced schedule's reply is not remembered, the visible draw goes first
from an idle gate, and ratio 1 scrolling and its cache are unchanged on all
three trees. The second change in the ruling's two-change rows paints in
about one render, against 25.8 s on pass 8's tree. But the budget rule
depends on the drawn grey being in the cache, and the neighbours that the
zoom-in itself prefetches evict it. After that, every change at the zoom
sends all three neighbours again.
