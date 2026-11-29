F-246 slice C pass 12: 1 defects, 1 smells, 1 nitpicks.

# F-246 slice C, independent review, pass 12

Commit 5cb91d45, fix round 11, read as `git diff HEAD^ HEAD` against
.claude/reviews/F-246-sliceC-pass-11.md and "Lead ruling after slice C
review pass 11" at the end of .claude/plans/F-246-design.md. Review only.
No tracked file was changed apart from this report.

The probe is .claude/scratch/glm/rev-246-p12/probe.mjs in the main
checkout, built on pass 11's fixture (four 32 by 32 ramps and one B image,
2 by 2 layout, cell 0 at Linear, DPR 1, 1600 by 1000). It observes
`/preview` through `page.on("request")`, `requestfinished` and
`requestfailed` only, with no route interception. "Neighbour first" means
some neighbour request of the change finished before the visible request.

## Pass 11 D1 measured on HEAD

| Run | Two-request changes | Neighbour first | Visible ask to paint |
|---|---|---|---|
| HEAD, 4800, zoom, 20 inverts, down, down, up | 22 | 0 | 3.0 to 3.7 s |
| Old ordering restored, same probe | 22 | 1 (invert 18, 6.0 s) | 3.0 s otherwise |

On HEAD every neighbour is dispatched about 10 ms before the visible
request finishes, which is the gap between the visible reply's headers and
the end of its body, so no neighbour exists while the visible draw renders.

- The prefetch still runs at fit: an invert sends the visible draw and two
  neighbours, 37 ms ask to paint.
- Scrolling onto a prefetched neighbour paints from the cache: 49 ms at
  4800 on both ArrowDown steps, 2 to 3 ms at fit.
- Ask to paint did not grow for a plain scroll at ratio 1: at fit the four
  scrolls after the first read 2 to 3 ms with no request, the same as pass
  11's 2 to 3 ms, and the first scroll's one neighbour is 3 ms.

## Defects

**D1. A state change made while the visible draw renders now dispatches
the new state's neighbours ahead of the new state's visible draw, every
time. The page sends a neighbour first by construction and the server
answers it first.**

page.html:5113 runs `sent` once the reply has arrived, and the caller's
`sent` at page.html:6852 is `() => schedulePrefetch(vp)`, which reads the
viewport as it is now, not the state the reply was asked for. A change
that keeps the pump's request alive, a second zoom step among them (the
zoom does not abort `mainAbort`, and `syncDisplayDraw` waits while
`mainBusy`), lands between the dispatch and the reply. The stale reply then
schedules the neighbours at the new extent synchronously inside
`postPreview`, and only after `fetchGrey` returns does the pump see
`moved()` and dispatch the new visible draw, about 20 ms later. The old
ordering never did this, because it scheduled at the dispatch, under the
state the dispatch named, and the next iteration's schedule aborted those
neighbours.

Measured, zoom to 4400 then 4800 one second later, four times, extents
stepping down by 40:

| Viewer | Neighbour first | Ask to paint |
|---|---|---|
| HEAD | 4 of 4, the new extent's neighbour sent 20 ms before the visible | 8.5, 8.5, 11.8, 11.1 s |
| Old ordering | 0 of 4, the stale neighbours aborted | 8.0, 7.9, 7.8, 7.7 s |

A reader who zooms twice inside one render of a large image waits one or
two extra renders for the frame they asked for, which is the user-visible
failure pass 11 D1 asked to remove, now deterministic for this gesture.
Inverts and scrolls are not affected because `showIndex` aborts the
visible fetch, so the stale reply throws before `sent`.

Fix: schedule only from a reply that is still current. In pumpMain pass
`sent: () => { if (!moved()) schedulePrefetch(vp); }`, so a stale reply
schedules nothing and the next iteration's own reply schedules for the
state the reader now names. A unit row can pin it: with a `sendPreview`
stub whose reply resolves after the viewport's key has changed, no
neighbour request may be sent before the new visible one. A browser row can zoom twice inside one render near 4800
and assert the first request after the second zoom is the visible one.

## Smells

**S1. The new browser row at interpolation.mjs:2545 to 2640 does not fail
reliably under the old ordering.**

With the old ordering restored in page.html and the release viewer
rebuilt, interpolation.mjs went red at interpolation.mjs:2630 in 3 of 4
runs (invert 1, invert 5, invert 2) and green in 1. With the implementer's
green first run that is 3 of 5. The race is about one change in five at
best (pass 11 measured 4 of 18, this pass's probe 1 of 22), and the row
has eight changes that carry the assertion, so the row misses the
regression roughly one run in four. The row is still worth keeping as the
admission-order evidence, but it cannot be the guard.

Fix: add a deterministic row that holds the visible reply. Either a unit
row in page-video.test.ts, beside "a prefetch job stays out of inflight",
that extracts `postPreview` with a `sendPreview` stub returning a promise
the test resolves by hand: assert `sent` is not called before the
resolve, is called once after a 200, is not called after a 410 followed by
a 410, and is not called when the promise rejects. Or a browser row whose
`page.route` handler holds only the change's first `/preview` request
(await a gate before `route.continue()`) for a second and asserts no
second `/preview` request event fires while it is held. Either one is red
on every run under the old ordering, because the old ordering sends the
neighbour in the same task as the visible fetch.

## Nitpicks

**N1. Three page.html comments still say the prefetch is scheduled at the
send point.** page.html:6848 to 6851 ("the builder calls back once the
request is dispatched"), page.html:6727 ("The pump schedules from its own
send point") and page.html:7953 ("`pumpMain` schedules from its own send
point") describe the pass 7 ordering this round replaced. Fix: say the
pump schedules from the visible reply. The interpolation.mjs dispatch-order
comments and assertion messages the ruling named do now say they read the
page's dispatch order and the route handler's forwards, not the server's
admission order, and the new row's comment says it reads the admission
order.

## Other checks

- `cargo test -p ocelli-folder-viewer`: green, 323 passed in the lib.
- `npx vitest run examples/folder-viewer`: 607 of 607 in 9 files.
- `npm run lint`: clean. `npx tsc --build --force`: clean.
- interpolation.mjs on HEAD: green, 232 s, the new row included.
  view-tools.mjs: green.
- `python3 scripts/prose_check.py`: clean over 2126 files.
- The duplicate declaration scan of page.html: clean.
- page.html was restored with `git checkout` after the mutation and the
  release viewer in target-f246c was rebuilt from HEAD last, byte
  identical to the HEAD build saved before the mutation. The `target/` at
  the worktree root made by vitest was removed. Every viewer the probes
  started was stopped by its PID.

Verdict: not clean. Round 11 closes pass 11's D1 for the changes pass 11
measured: 0 of 22 neighbour-first changes at 4800, the prefetch runs at
fit, a prefetched neighbour paints from the cache and a plain scroll at
ratio 1 did not slow down. Scheduling from the reply reads the viewport
too late, so a change made during the render puts the new state's
neighbour on the wire first (D1), and the new row catches the old ordering
only about three runs in four (S1).
