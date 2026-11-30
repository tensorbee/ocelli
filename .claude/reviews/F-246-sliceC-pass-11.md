F-246 slice C pass 11: 1 defects, 0 smells, 0 nitpicks.

# F-246 slice C, independent review, pass 11

Commit 3af96a08, fix round 10, read as `git diff HEAD^ HEAD` against
.claude/reviews/F-246-sliceC-pass-10.md and "Lead rulings after slice C
review pass 10" at the end of .claude/plans/F-246-design.md. Review only.
No tracked file was changed apart from this report.

The probe is .claude/scratch/glm/rev-246-p11/probe.mjs in the main
checkout. It builds the suite's fixture (four 32 by 32 ramps and one B
image, 2 by 2 layout, cell 0 at Linear, DPR 1, 1600 by 1000) and observes
`/preview` through `page.on("request")` and `requestfinished` only, so no
route interception. It reads `cache`, `cacheBytes` and the painted key
after each change, once the gate has read zero three times.

## Pass 10 findings

| Finding | State | Evidence |
|---|---|---|
| D1 | Closed | Measured below. The unit row and the browser row both go red on their own |
| S1 | Closed | M1 below |

### D1 measured on HEAD, no route interception

Ask to paint is from the change to the painted key matching the current
key with the pump idle. "Sent" is the `/preview` requests the change
dispatched, the visible draw included.

| Extent | Change | Sent | Ask to paint | Drawn grey cached after |
|---|---|---|---|---|
| 4800 | zoom from fit | visible + 1 neighbour | 3.0 to 3.9 s | yes, 9 of 9 pages |
| 4800 | invert | visible + 1 neighbour | 3.0 to 3.3 s | yes |
| 4800 | ArrowDown onto the prefetched neighbour | 1 neighbour | 31 to 88 ms, from the cache | yes |
| 4800 | ArrowDown again onto the next prefetched neighbour | 1 neighbour | 28 to 42 ms, from the cache | yes |
| 4800 | invert, then ArrowDown 800 ms later | 2 aborted, then visible + 1 neighbour | 5.9 to 10.3 s | yes |
| 6456 | zoom, invert, each scroll | visible only | 5.4 to 6.0 s | yes |
| 6456 | invert, then ArrowDown 800 ms later | 1 aborted, then visible only | 12.1 s | yes |
| fit (404) | invert | visible + 2 neighbours | 44 ms | yes |
| fit (404) | ArrowDown | 1 neighbour (the one not yet cached) | 3 ms | yes |
| fit (404) | ArrowDown, ArrowUp | nothing | 2 to 3 ms, from the cache | yes |

The cache never exceeds 46 MB at 4800 (two 23 MB greys) and holds the
drawn grey on every page. HEAD^'s viewer, same probe, shows the pass 10
defect: at 4800 three neighbours are sent and the drawn grey is evicted
after the zoom, the invert and the scroll. So the running total closes it.
The prefetch still runs at fit, and scrolling onto a prefetched neighbour
paints from the cache at fit and at 4800. At 4800 the budget holds two
greys, so ArrowUp back onto the image before is a 3 s render: the forward
neighbour's reply takes the older slot, which is the forward-first order
the ruling chose.

The 6456 and 4800 "invert then scroll" times above the one-render figure
are the admitted render-on of the aborted invert draw, which pass 10 already
described, plus the race in D1 below.

### Mutations

| Mutation | Result |
|---|---|
| M1, pass 7's `inflight.set(key, tracked)` block restored in page.html | red: "a prefetch job stays out of inflight" and "a reply that resolves after a replacement schedule is not remembered". The first row now fails on its own |
| M2, `planned += greyLen` commented out | red: "a budget that holds two greys but not four sends one neighbour" only |
| M3, the eviction threshold in `rememberGrey` cut to 0.6 of the budget, release viewer rebuilt | interpolation.mjs red at :1553, the scroll's request count. The evicted drawn grey is asked for again, so the count trips first |
| M4, the prefetch reply deletes the painted key between 4000 and 6000 square, release viewer rebuilt | interpolation.mjs red at the `cache.has(paintedKey)` assertion, every count assertion before it green |

### The `cache.has(paintedKey)` assertion

It can fail on its own (M4), and it is read at the right time: a logged
copy of the row showed the neighbour reply already remembered at the read
and the same cache 6 s later. It is near redundant in practice. Under the
running total the only greys newer than the drawn one are the one
neighbour, so an over-eviction can only reach the drawn grey through a
change that also re-asks for it, and the count assertions catch that
first (M3). It still pins a class the counts cannot see, a cache entry
dropped without a re-ask, so it should stay. Not a finding.

### Other checks

- `cargo test -p ocelli-folder-viewer`: green, 323 passed in the lib. The
  first run, made while vitest ran beside it, failed
  `serve::tests::a_pooled_server_posts_and_previews_on_two_workers` once.
  It passed three of three alone and on the full rerun. This diff touches
  no Rust.
- `npx vitest run examples/folder-viewer`: 607 of 607 in 9 files.
- `npm run lint`: clean. `npx tsc --build --force`: clean.
- interpolation.mjs on HEAD: green, 185 s. view-tools.mjs: green.
- `python3 scripts/prose_check.py`: clean over 2125 files.
- The duplicate declaration scan of page.html: clean.
- page.html and interpolation.mjs were restored with `git checkout` after
  each mutation and probe, and page.html matches HEAD byte for byte. The
  release viewer in target-f246c was rebuilt from HEAD last. The `target/`
  at the worktree root (made by vitest) was removed. Every viewer the
  probes started was stopped by its PID.

## Defects

**D1. Without route interception the server can answer a neighbour before
the visible draw, so about one change in five at a zoomed extent paints
one render late. Pass 7's ruling "the visible draw is first and is
answered before any neighbour" is not met in a real browser.**

page.html:5101 to 5103 dispatches the visible `fetch` and then runs `sent`,
which calls `schedulePrefetch` (page.html:6848) in the same task, so the
neighbours' `fetch` calls follow within the millisecond. The browser puts
them on separate connections, and which request reaches serve.rs's render
gate first is a race. The suite cannot see it: interpolation.mjs:1913 and
its siblings assert the order `capturePreviews` saw, which is the page's
dispatch order through the route handler, not the order the server
admitted.

Measured on HEAD, same probe, two-request changes at 4800 square: 4 of 18
answered the neighbour first. The visible paint then took 6.1 s instead
of 3.1 s on an invert or ArrowUp, and 9.2 to 10.3 s instead of 6.0 s on
invert then scroll. At 3000 square, where all three neighbours are sent,
1 of 6 invert-then-scroll changes served the visible draw third, 4.7 s
instead of 2.3 s. HEAD^'s viewer shows the same race (11.9 s on one
invert then scroll at 4800), so this round did not cause it. A reader who
zooms a large image and pages through it sees a random one in five pages
stall for an extra render.

Fix: schedule the prefetch from the visible reply, not from its dispatch.
Move the `sent` call in `postPreview` (page.html:5103) to after `await
pending` resolves with a non-410 status, so no neighbour request exists
until the server has answered the visible one. The gate renders one grey
at a time, so this costs one round trip and no throughput. Then replace
the order assertion at interpolation.mjs:1913 with a row that observes
`requestfinished` without route interception at an extent near 4800 over
at least six invert or scroll changes, and asserts the visible request
finishes first on every one. Reverting the move must turn it red.

Verdict: not clean. Round 10 closes pass 10's D1 and S1: the budget is a
running total, the drawn grey stays cached at 4800, 6456 and fit, the
prefetch still runs at fit, a prefetched neighbour paints from the cache,
and both unit rows and the browser row fail on their own. One defect
remains from an earlier round: the visible draw and its neighbours race to
the server, so the pass 7 ordering holds on the wire the page sends but
not at the render gate.
