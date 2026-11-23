# F-275 review, final tree pass 1

**Reviewed**: `sprint/s48` HEAD `57008d7d`, story material landed in the integration commit `11ff810a`, read through `git diff main..HEAD` over the plan's file list: `examples/folder-viewer/src/page.html` (`ensureSeriesWindow` 6614 to 6646, `askSeriesWindow` 6686 to 6775, `markChanged` 6875 to 6913), `examples/folder-viewer/tests/browser/auto.mjs`, `examples/folder-viewer/tests/preview.rs` 9643 to 9702, `README.md`, `use.html`, `more.html`, `docs/lld/cache.md`. Unstaged paths present during the pass and not part of this review: `docs/sprints/CURRENT_SPRINT.md` and `examples/folder-viewer/src/render-worker.js`, both modified by another participant. This pass did not write them.
**Author / reviewer**: story authored by GLM through OpenCode, per the earlier review records. Reviewer is an independent Claude microscope pass in a fresh context. It wrote none of the story material.
**Result**: 0 defects, 0 smells, 5 nitpicks

## Acceptance challenged

- **AC9 census, re-derived on HEAD.** Counted with `grep -cF` on page.html. `seriesWindows.set` appears once (6626, inside `ensureSeriesWindow`). `seriesWindows.delete` and `seriesWindowRefused.delete` appear 0 times. The three clears appear once each (6555 to 6557, `dropCache`). `seriesWindowRefused.add` appears twice (6632, 6639), both in `ensureSeriesWindow`. `entry.files` is read once (6623).
- **AC8.** `markChanged` (6878 to 6913) names no series-window map.
- **AC12 at the real commit point.** The question was whether F-280's later `askSeriesWindow` transport retry breaks the final recheck. It does not. The `retried` counter is separate from the stale `continue`, and the recheck at 6623 runs with no `await` before the synchronous `set` at 6626. The plausible wrong behaviour is a commit of the stale answer when the change lands in the microtask gap after `askSeriesWindow` resolves. Mutant M7 rejects it, see Evidence.
- **AC1, AC3, AC4, AC5, AC6 and AC7** were replayed through the real browser cases on this tree. The plausible wrong behaviours are a drop on change, which shows as a second request, treating a 410 as a refusal, setting a stale 200, and carrying the entry across a reopen. Each case asserts its exact reply sequence, and every sequence was observed as specified.
- **Composition.** F-274's `fileWindowNumbers` reads `seriesWindows.get(...)` only for `center` and `width`, so the new `files` field on the entry reaches no wire and no label.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `cargo test -p ocelli-folder-viewer --test preview` | HEAD working tree, default `target/` | now | 0, 163 passed, including `the_changed_file_leaves_the_pooled_series_window_intact` |
| `node examples/folder-viewer/tests/browser/auto.mjs` | release viewer rebuilt by `ensureViewerBinary("release", true)` at 09:56 from this tree, Chromium via `tools/bench` | now | 0. `changed keep` reopen `WW 515.999  WL 269.9995`, `changed outside` sampled 16 skipped 0, `changed held` 410 then 200, `changed discard` 200 then 200, `changed twice` 1 forget and 0 new requests, `changed microtask` 200 then 200 committed skipped 1 |
| M5: `seriesWindows.delete(...)` inserted into `markChanged`, then the preview pin | page.html mutated, reverted with an edit | now | 101, the pin FAILED. Reverted and confirmed absent |
| M7: final recheck disabled (`changedFiles.has(file) && false` at 6623), release rebuild, `auto.mjs` | page.html mutated, reverted, release rebuilt again after the revert | now | 1. `changed microtask: 200, committed sampled 16 skipped 0`, "the wrapped askSeriesWindow resolved 1 times, wanted 2", "the replies were 200, wanted two 200s". Old-page semantic RED reproduced |
| Earlier mutation receipts (mutant A delete, mutant B discard removed) | tree `04795f64` | prior, `.claude/reviews/F-275-implementation-independent-pass-2.md` | not re-relied on. M5 and M7 replace them on this tree |

## Defects

None.

## Smells

None.

## Nitpicks

### N1, carried from pass 1 and 2: the re-ask round has no generation check
`examples/folder-viewer/src/page.html:6635` to 6636. The fall-through adds `newly` to `seen` and re-asks without the `generation !== cacheGeneration` check that both terminal branches make. Reachable only when a `markChanged` and a `readFolder` land in the same microtask gap. It ends without wrong state, because the set and the refusal branches recheck. Unchanged on HEAD.

### N2, carried: the same-job check compares equal on two undefined reads
`examples/folder-viewer/tests/browser/auto.mjs:1061`. Adding `&& window.__ac12.jobs[0] !== undefined` closes it.

### N3, carried: README hard wrap
`README.md:786` is 109 columns in a paragraph wrapped near 75.

### N4, carried: `jobsEnded`'s post-wait read is tautological
This is the pass 2 N4, unchanged. The wait itself is the load-bearing part.

### N5, the More row's evidence clause goes stale at close
`examples/folder-viewer/src/more.html:190` says "its auto.mjs rerun and preview pin are still open". Both ran green on this tree in this pass. The row is Partial, which matches the backlog's `pending`, so it is not false today. `/complete-feature` step 10 must replace the clause when the story closes.

## Verified clean

- The keep rule, end to end: after pooling, before the first view, a held request, a held response, a reopen, a duplicate mark and the AC12 microtask gap. All seven were observed in the browser on this tree.
- The pin is a real guard (M5), and the final recheck is a real guard (M7).
- The F-280 composition: the transport retry, the 503 busy loop, the stale discard and the 410 re-post loop each keep their own bounded counter.
- The documents. README 371 and 781 to 786, use.html 920, more.html 487 and cache.md 318 each carry all five clauses of the plan's documentation impact, including "may differ from a reopen", and they agree with the observed behaviour. No em-dash or semicolon appears in the added rows.
- AC10. `git diff main..HEAD` touches `serve.rs`, `series_window.rs` and `held.rs` only for other stories, and this story's plan names none of them. Attribution was by plan file list, not by commit, because the work landed in one integration commit.

## Limitations and handoff

- `bin/ocelli.sh gate viewer-browser` was not run whole. Only `auto.mjs` was. Sprint verification owns the gate.
- The backlog status is `pending`. This pass is a bounded clean review of the final tree, not a story close.
- The other participant's unstaged `CURRENT_SPRINT.md` and `render-worker.js` edits were not reviewed and were left untouched.
