F-246 slice C pass 13: 0 defects, 0 smells, 0 nitpicks.

# F-246 slice C, independent review, pass 13

Commit b929c22b, fix round 12, read as `git diff HEAD^ HEAD` against
.claude/reviews/F-246-sliceC-pass-12.md and "Lead rulings after slice C
review pass 12" at the end of .claude/plans/F-246-design.md. Review only.
No tracked file was changed apart from this report.

The probe is .claude/scratch/glm/rev-246-p13/probe.mjs in the main
checkout, pass 12's probe unchanged (four 32 by 32 ramps and one B image,
2 by 2 layout, cell 0 at Linear, DPR 1, 1600 by 1000). It observes
`/preview` through `page.on("request")`, `requestfinished` and
`requestfailed` only, with no route interception. The viewer is the
release build in target-f246c, which embeds HEAD's page.html (the binary
holds the string `if (!moved()) schedulePrefetch`).

## Pass 12 D1 measured on HEAD

Zoom to near 4400 square, wait one second, zoom to near 4800 square, four
times with the extents stepping down by 40, back to fit between runs.
"Ask to paint" runs from the first zoom and includes the one second wait.
"After the second zoom" runs from the second zoom to the paint.

| Run | Requests | Neighbour first | Ask to paint | After the second zoom |
|---|---|---|---|---|
| 0 | V4400, V4800, N4800 | no | 5.8 s | 4.8 s |
| 1 | V4360, V4760, N4760 | no | 5.5 s | 4.5 s |
| 2 | V4320, V4720, N4720, N4720 | no | 5.8 s | 4.8 s |
| 3 | V4280, V4680, N4680, N4680 | no | 5.3 s | 4.3 s |

The neighbour finished before the new visible draw in 0 of 4 runs. The
first zoom's stale reply scheduled nothing, and every neighbour was
dispatched about 10 to 20 ms before the new visible draw's request
finished, which is the gap between its headers and the end of its body.
Pass 12 measured 8.5 to 11.8 s on round 11 and 7.7 to 8.0 s on the old
ordering for the same gesture.

- Inverts and scrolls at 4800: 22 two-request changes, 0 neighbour first,
  3.1 to 3.4 s ask to paint, the visible request sent first on every one.
- The prefetch still runs at fit: an invert sends the visible draw and two
  neighbours, 51 ms ask to paint.
- A prefetched neighbour paints from the cache: 36 ms and 49 ms on the two
  ArrowDown steps at 4800, 2 to 7 ms at fit.

## S1, the unit row

page-video.test.ts:527 was split into one `it` per case in an untracked
copy, run, and deleted afterwards.

- On HEAD all four cases are green.
- With postPreview restored to the send-point ordering (`sent()` right
  after `sendPreview` is called, before the await), the 200, repeated 410
  and rejection cases went red on 3 of 3 runs and the moved case stayed
  green, as it stubs `fetchGrey`.
- With pumpMain's `sent` restored to the unconditional
  `() => schedulePrefetch(vp)`, the moved case and the committed row went
  red on 3 of 3 runs, with `schedule` called twice.

Each case is red on every run under the ordering it guards. page.html was
restored with `git checkout` after each mutation and the release viewer
was not rebuilt from a mutated tree.

## N1

page.html:6726 to 6729, page.html:6848 to 6856 and page.html:7957 now say
the pump schedules from the visible reply, and only while the viewport
still names the state the request was sent under.

## Other checks

- `cargo test -p ocelli-folder-viewer`: green, 323 passed in the lib.
- `npx vitest run examples/folder-viewer`: 608 of 608 in 9 files.
- `npm run lint`: clean. `npx tsc --build --force`: clean.
- interpolation.mjs on HEAD: green, the new rezoom row included, which
  measured 3 requests, 2 visible and 1 neighbour at 4400 then 4800.
  view-tools.mjs: green.
- `python3 scripts/prose_check.py`: clean over 2127 files.
- The duplicate declaration scan of page.html: clean.
- The `target/` at the worktree root made by vitest was removed. Every
  viewer the probes and suites started was stopped by its PID.

Verdict: clean. Round 12 closes pass 12's D1: a second zoom inside one
render no longer puts the new state's neighbour ahead of its visible draw,
and the gesture paints sooner than either earlier ordering. The unit row
pins both halves of the schedule deterministically.
