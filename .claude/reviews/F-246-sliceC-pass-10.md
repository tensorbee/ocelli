F-246 slice C pass 10: 1 defects, 1 smells, 0 nitpicks.

# F-246 slice C, independent review, pass 10

Commit 7eafa12d, fix round 9, read as `git diff HEAD^ HEAD` against
.claude/reviews/F-246-sliceC-pass-9.md and "Lead rulings after slice C
review pass 9" at the end of .claude/plans/F-246-design.md. Review only.
No tracked file was changed apart from this report.

The probe lives in rev-f246c-p10. It is the suite's own fixture (four
32 by 32 ramps, 2 by 2 layout, cell 0 at Linear, DPR 1) with no route
interception. It wraps `window.fetch` and records dispatch, reply and
outcome per `/preview` request, and reads `cache` after each change.

## Pass 9 findings

| Finding | State | Evidence |
|---|---|---|
| D1 | Closed at 6456. Open at an extent where two greys fit and four do not | Measured below, and D1 of this pass |
| S1 | Abort and stale-reply guard pinned. The inflight row is vacuous | Mutations below, and S1 of this pass |
| N1 | Logged, and the cause found. Not a product defect | Below |

### D1 measured at 6456, no route interception

From fit, at index 0, `zoomAt` to 6456 square:

| Change | Requests sent, in dispatch order | Served order | Ask to paint | Drawn grey cached after |
|---|---|---|---|---|
| Zoom in from fit | img 0 at 6456 only | img 0 at 5.48 s | 5.6 s | yes |
| Invert | img 0 inverted only | img 0 at 5.43 s | 5.6 s | yes |
| Invert, then ArrowDown 800 ms later | img 0 (aborted at 813 ms), then img 1 | img 1 at 10.8 s | 11.0 s from the invert, 10.2 s from the scroll | yes |

No neighbour at 6456 is sent on any change. The scroll pays two renders
because the invert's own draw was already admitted when the scroll aborted
it, which is serve.rs's documented render-on for an admitted request, not a
prefetch. The cache ends each change holding the drawn grey alone (40 MB),
and cell 1's fit grey is evicted by the drawn grey itself, which no
prefetch rule can prevent.

Small extent: a scroll at fit (404 square) prefetches the missing
neighbour (one request, img 3 at 404, the other two already cached), and
the cache then holds all three neighbours and the drawn grey.

Mutation M4, HEAD with the pass 9 cache reading
`greyBytes(cache.get(vp.paintedKey)) + greyLen` put back: interpolation.mjs
red three of three at interpolation.mjs:1420, "the zoom-in change asks for
the drawn image alone". The new row pins the rule.

### S1 mutations, page.html mutated, page-video.test.ts untouched

| Mutation | Result |
|---|---|
| M1, the abort replaced by pass 8's `if (vp.prefetchAbort.signal.aborted) ...` | red, "a second prefetch schedule aborts the first schedule's signal" |
| M2, pass 7's `inflight.set(key, tracked)` block restored | red, but only "a reply that resolves after a replacement schedule is not remembered" (its call count is 3, not 6). "a prefetch job stays out of inflight" stays green |
| M2b, a simpler `inflight.set(key, job)` with a finally delete | same as M2 |
| M3, `signal.aborted ||` removed from the reply guard | red, "a reply that resolves after a replacement schedule is not remembered" |

### N1

interpolation.mjs on HEAD's release viewer: five plain runs and four runs
of a scratch copy with extra logging, nine of nine green at 130 to 137 s,
no `waitBacking` timeout.

The cause is the pass 9 budget rule under the suite's route interception.
The scratch copy logged the `/preview` queue at the moment of the resize:

- On M4 (the cache reading), the cap row's zoom to 6456 sends the drawn
  image and three 6456 neighbours. The neighbours were still unserved at
  the resize and `/held` read 41,679,936 grey bytes in a reply. The resize
  leg's 190 draw then took 15.9 s to paint, against the leg's 20 s wait.
- On HEAD the same point shows one 6456 request, served, `/held` at zero,
  and the resize paints in 408 ms.

`capturePreviews` answers through `route.fetch()`, so a page abort never
reaches serve.rs and every sent neighbour renders. The logged state
`canvas [404,404] want [190,190] mainBusy true owedDraw false` is the pump
waiting on its 190 request behind those renders. It is not a resize that
never lays out: when the reply returns, `moved()` sees the new key and the
loop asks again (page.html, pumpMain's `if (moved()) continue`). In a real
browser the schedule's abort takes the queued neighbours off the server.
The flake belonged to the tree before this round, and HEAD's D1 removes
it. No further change is needed.

### Other checks

- `cargo test -p ocelli-folder-viewer`: green, 0 failed.
- `npx vitest run examples/folder-viewer`: 606 of 606 in 9 files.
- `npm run lint`: clean. `npx tsc --build --force`: clean.
- `view-tools.mjs`: green.
- `python3 scripts/prose_check.py`: clean over 2124 files.
- The duplicate declaration scan of page.html: clean.
- The release viewer in target-f246c was rebuilt from HEAD after the last
  mutation and matches the HEAD copy byte for byte. page.html was restored
  with `git checkout` after each mutation. The `target/` at the worktree
  root was removed. Every viewer the probes and suites started was stopped
  by its PID.

## Defects

**D1. The budget check is per neighbour, not per schedule. At an extent
where the drawn grey and one neighbour fit the budget but the drawn grey
and three do not, the prefetch still evicts the image the reader is
looking at.**

page.html:7996 tests `drawnLen + greyLen > CACHE_BYTE_BUDGET` for each
neighbour on its own and never adds the neighbours already admitted in the
same schedule. Between about 4100 and 5800 square at ratio 1 (one grey
above a quarter of the 64 MiB budget, two below it), every neighbour
passes, three are sent, and the replies push the cache over budget.
`rememberGrey` then evicts the oldest entry, which is the drawn grey.

Measured at 4800 square (23 MB a grey), no route interception, invert then
ArrowDown 800 ms later onto index 1: the visible draw is sent with
neighbours 2, 3 and 0. Served at 5.97, 8.94, 11.93 and 14.89 s. Afterwards
`cache.has(paintedKey)` is false, the cache holds only neighbours 0 and 2,
and neighbour 2 (the next frame in the scroll direction) survives only by
order. So a reader who zooms a large image (a mammogram at 1.5 times, or
any image wheel-zoomed into this band) and scrolls pays three speculative
renders, about 9 s of server time at this extent. The frame they are
reading is not cached, so scrolling back or inverting again is a full
render. A change made in those 9 s also waits behind whichever neighbour
render the gate has admitted. The ruling's sentence "a neighbour reply
never evicts the image the reader is looking at" is not met there. The
suite stays green because its rows sit at fit (where four greys fit) or at
6456 (where one neighbour does not).

Fix: carry a running total through the loop. Start it at `drawnLen`, skip a
neighbour when `planned + greyLen > CACHE_BYTE_BUDGET`, and add `greyLen`
to it when the neighbour is sent. The offsets are already ordered forward
first, so the frame the reader scrolls to next is the one kept. Add a unit
row beside page-video.test.ts:451 with a budget that holds two greys and
not four, and assert that one request is made, not three. Mutating the
total back to `drawnLen` must turn it red.

## Smells

**S1. "a prefetch job stays out of inflight" cannot see the behaviour it
names.**

page-video.test.ts:466 builds its neighbours from `fixture().image`, which
carries `video`, so `videoImage(image)` is true. Every form of
`schedulePrefetch`, pass 7's included, already kept video jobs out of
`inflight`, so `inflight.size` is 0 under the mutation too (M2 and M2b
above, green). The inflight exclusion is caught only by the stale-reply
row at :480, which uses plain images and fails on its request count. A
later change to that row's count or setup would leave the exclusion
unpinned with a row whose name says it is pinned.

Fix: build the row's images from the non-video `plain` shape the :480 row
uses, and have `request` return a promise that never settles, so the check
does not depend on when a `finally` would delete the key. Confirm M2 turns
this row red.

Verdict: not clean. At 6456 the ruling holds: one request a change, the
visible draw served first, the drawn grey kept, and the prefetch still runs
at fit. The abort and the stale-reply guard are pinned, and the resize-leg
flake is explained and gone at HEAD. Two items remain. The budget sums the
drawn grey with one neighbour at a time, so the eviction comes back in the
band below 6456. And the inflight unit row is green with or without the
behaviour it names.
