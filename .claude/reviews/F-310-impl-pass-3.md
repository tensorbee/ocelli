# F-310 implementation, review pass 3

Reviewer: independent agent, not the author, fresh to the story.

Tree reviewed: staged `1bd02f1e88a046af71a12932ff7b450e023be306`. Experiments ran
in a private worktree built from that tree, with its own cargo target, both
since removed. The canonical index was not touched, and `git write-tree` there
still prints the same hash.

**Count: 0 defects, 0 smells, 1 nitpick.**

The whole staged story was read. The delta since pass 2's tree `27c7193c` is
seven files: `held.rs`, `serve.rs`, `auto.mjs`, the MPEG-2 receipt and its
test, the plan and `docs/lld/dicom-ingest.md`. Those got the closest reading.
The points pass 2 settled were not re-derived.

## What was executed

| Check | Result |
|---|---|
| `cargo test -p ocelli-folder-viewer --lib compare` | 44 pass |
| `cargo clippy -p ocelli-folder-viewer --all-targets -- -D warnings` | exit 0, warnings only from vendored crates |
| `node --test` on changed, mpeg2-scrubber-case-receipts, chrome-identity, native-video-capability | 120 pass |
| `test_verify_ledger`, `test_sprint_workflow`, `test_guard_readers`, `test_guard_catalogue`, `workflow-commands-test.py` | all OK |
| `deviation_check.py` | 38 deviations, OK |
| `prose_check.py`, `sync_agent_skills.py --check` | clean |

Browser, Playwright and `gate guards` were not run, as the lead asked.

## Mutations

| Mutation | Result |
|---|---|
| `verifySuperseded` drops the issue-before-selected check | 2 red |
| `/preview`'s accepted refusal becomes `video-stale` | 2 red |
| any 409 is accepted, whatever its code | 2 red |
| a 200 with a refusal code is accepted | 1 red |
| `compare_route` returns a body refusal before releasing (N1 undone) | red, the header test at `serve.rs:15229` |
| `release_compare` with no page releases another page's hold (N2 undone) | red, the two-pages test |
| a page-less-number release ignores the page | red, the two-pages test |

Each mutation was reverted before the next.

## Pass 2's fixes

- **S1, closed set.** Read against the server's refusal paths.
  - `/video-want` refuses with `video-format` 400, `video-gone` 410, `video-stale` 409 or `video-busy` 503 (`video_upload.rs:43-60`, `VideoWantError`). `/video-source` adds `video-size`, `video-not-video`, `video-instance`, `video-demux` and the decode refusals.
  - Only `video-stale` comes from a newer issue. Gone means the file left, busy is the inflight quota (`held.rs:577`, `1726`, `1840`), and the rest are product refusals of the file. The client surfaces 503 as error 14 and 410 as 17 (`video-folder-page.ts:128`), so neither is a silent supersede.
  - `/preview` on a video file answers `video-frame-required` when the frame is not uploaded yet (`serve.rs:2553`, `2807`, `2828`), and the client answers that with a want and a retried preview (`video-folder-page.ts:169`, `252`). It can also answer 410 for a gone file or 503 when no workspace is free. The 503 for a closed peer reaches no browser, so the receipt already refuses it as never answered.
  - The issue rule is sound because issues are per cell and the receipt pins slot 0 (`verifyWant`). A stale want always carries a lower issue than the one that staled it.
  - Conclusion: the set is complete for what a supersede produces. A 503 or 410 on scrub traffic is a product failure the receipt should refuse, so it cannot fail spuriously on a legitimate supersede.
- **N1.** `compare_route` now computes the ids, answers, and calls `release_compare` on every path, including a body with no two ids. The test covers `not json` (number 2, nothing at or before it) and `{}` (number 3, releases). A request refused in `parse_header`, for example a malformed `X-Ocelli-Hold`, never reaches the route and releases nothing. That is the same once-only header rule pass 2 accepted.
- **N2.** `release_compare(ids, page, compare)`: no page releases nothing, page with number releases that page's holds numbered at or before it, page without number releases that page's holds on `ids`. Matches the doc comment and `docs/lld/dicom-ingest.md:431-434`. The shipped page always sends both headers.
- **N3.** The node-side `bodyKey` and the in-page key both take the path and every `x-ocelli-*` header sorted by lower-case name. Playwright's `request.headers()` and `Headers.entries()` both lower-case names, and the client passes headers as a plain object through `init`, which the wrapper reads.
- **Job 1, `drawn(page)`.**
  - `showIndex` runs synchronously in the keydown handler (`page.html:16777`), so `viewIndex`, and with it `currentImage(vp)`, has moved before `keyboard.press` resolves. The wait therefore targets the slice the key selected.
  - `vp.paintedImage = image` is assigned in the same synchronous block as `vp.shownWindow` (`page.html:9314-9318`), so once the predicate holds, the window on screen is the one drawn with the current frame.
  - `settle` and `sample` still run after it for every slice, so each slice's window is still read and compared. The wait only moves the sample later. It cannot replace a wrong window with a right one, and a fault ends it, which `sample` then reads.
  - A transient wrong window that corrects itself before the sample would be missed, but `settle`'s 150 ms already had that property before this change.

## Challenge the author did not test

A superseded `/video-want` answered 503 `video-busy`. Not in the closed set, so the receipt refuses it. Reading the client and the server showed this is right: busy comes from the inflight quota, not from a supersede, and the page surfaces it as an error.

## Nitpick

- **N1.** The in-page tee key in `watchBoundary` (`mpeg2-scrubber-case-receipts.mjs`, the `named` filter and sort inside `addInitScript`) duplicates `bodyKey` by hand, because the init script cannot close over module scope. The node test covers only `bodyKey`, so a drift between the two would show only as a fallback miss in a browser run. A miss makes the receipt fail rather than pass. Passing `bodyKey.toString()` as the init script's argument, or a comment naming the twin, would remove the drift.

## Not exercised

- Any browser run, including `compare.mjs`, `auto.mjs`, `marks.mjs` and command 04.
- `gate guards`, `gate viewer-browser` and the Mac half.
