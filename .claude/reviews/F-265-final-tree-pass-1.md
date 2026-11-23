# F-265 review, final tree pass 1 (completed by operator ruling)

**Reviewed**: `sprint/s48` HEAD `57008d7d`, tree `328e0879`, the story material landed in the integration commit `11ff810a`. Close-out delta read as `git diff a72a1261 11ff810a`: for F-265 it is the AC23 positive control in `examples/folder-viewer/tests/browser/waveform-boundary.mjs` and the F-265 row of `examples/folder-viewer/src/more.html:162`. Unstaged during the pass, not mine and not reviewed: `docs/sprints/CURRENT_SPRINT.md`.
**Author / reviewer**: story authored by GLM, Claude agents and the coordinator per the progress record. Reviewer is an independent Claude microscope agent (reviewer B) that wrote none of this material.
**Result**: 0 defects, 1 smell, 1 nitpick

## Acceptance challenged

- AC23, the strengthened boundary observer. The plausible wrong outcome it must reject is a zero adapter count that could never have been nonzero. Challenged by mutating the counted wrapper itself so it no longer counts, rebuilding the release viewer, and running the file.
- AC17, the caliper. Mutated `deltaValue` to a signed difference in `packages/core/src/waveform.ts`, which AC17 names as a wrong implementation.
- AC4 and AC26's derived figures recomputed by hand: 0xFFFF, 0x7FF and 0xF800 at Bits Stored 12 give -1, 2047 and -2048, and `x * 0.001 * 2.0 - 1.5` gives -1.502, 2.594 and -5.596. `WAVEFORM_MAX_SAMPLES` is 4,194,304 (`crates/ocelli-dicom/src/waveform.rs:91`), 12 * 349,525 = 4,194,300 fits and 12 * 349,526 = 4,194,312 does not, and 349,525 / 200 Hz = 1747.625 s, as `use.html:1025` states.
- AC26 and the operator completion ruling of 2026-11-23 (plan `:2271`), read against the More row. See S1.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `cargo test -p ocelli-dicom --test waveform --test waveform_record` | tree 328e0879 | now | 0, 32 and 7 passed |
| `npx vitest run packages/core/src/waveform.test.ts` | same | now | 0, 117 passed |
| Mutation: `deltaValue: value1 - value0` (`waveform.ts:1425`) | same | now | red, 2 failed including "measures the AC17 caliper in the start lane's unit, reversed and cross-lane". Reverted |
| `F265_VIEWER_BINARY=<release> node tests/browser/waveform-boundary.mjs` | release viewer from `ensureViewerBinary("release", true)` on this tree, wasm and core dist built from this tree at 10:11 | now | 0, zero counters during ECG display, positive control "the worker counter moved one counted attempt and the observational wrapper moved with it", `adapterWrapper.gpu` true |
| Mutation: `adapterRequests += 0;` in `countedRequestAdapter` (`render-worker.js:1795`), release viewer rebuilt | same | now | red, `AssertionError: the arming stage must move the worker adapter counter`. Reverted and the viewer rebuilt, the rebuilt binary holds no mutated text |
| `npx vitest run page-remote.test.ts` | same | now | 0, part of 223 passed, includes the remote corner-notice cases the close-out added |

`git status --short` showed only the unrelated `docs/sprints/CURRENT_SPRINT.md` edit after every revert.

## Defects

None.

## Smells

### S1, the completion record carries only the remote-route rows, while AC26's cornerstone comparison is stated open

**Where**: `.claude/plans/F-265-design.md:2271` to `:2275` against `examples/folder-viewer/src/more.html:162` and AC26 at plan `:1558`.
**What**: AC26 requires the More row to move "to the delivered state" and to name "the measured cornerstone comparison". The close-out changed the row from Implemented to Partial and it says "The measured cornerstone comparison for this feature is pending", which `F-265-documentation-independent-pass-3.md` also records as "stated as pending rather than carried". The operator's completion note says only that "the rows that rest on the remote route are recorded as depending on" F-202 and F-245. The cornerstone comparison is not a remote-route row, so it is neither met nor carried in the record a completion commit will cite.
**Failure mechanism**: `/complete-feature` writes the provenance and status from the plan's acceptance record. Completing against this record marks F-265 done with AC26 silently partial, and nothing schedules the comparison, since no backlog row names it (F-285 is the first-draw benchmark, not the comparison).
**Expected vs actual**: expected, the completion section names every row completed short, AC26's comparison among them, with its owner. Actual, only the remote-route rows are named.
**Smallest fix**: one sentence in the plan's "Operator decision on completion" section naming AC26's measured cornerstone comparison as carried, with the story or sprint that owns it, or an operator ruling that the comparison is satisfied by the plan's source comparison, in which case the More row's "pending" sentence is changed to match. No code change.

## Nitpicks

- N1. `waveform-boundary.mjs:360` says "The page posts the stage", but the post comes from this test through `page.evaluate`, and no page code sends `probeAdapter`. "This file posts, from the page realm," would be exact. The header's "no reply is injected" stays true, because the post is a request. Related and outside F-265's write set: `render-worker.js:61` to `:64` says the page sends `probeAdapter` "under the serving arming setting", and the tree has no such setting and no page call site (`grep probeAdapter page.html` finds nothing). That sentence belongs to F-202 and is carried there.

## Verified clean

- The positive control runs after every zero read on the same worker pair (`workers.length` 2), its counter moves by exactly one, the WebGL2 count stays 0, and the observational wrapper moves with it. The mutation shows the file now fails when the counter is dead, so the zero reads are live observations.
- The extra stage the control posts is an activating stage on a bound canvas, so it re-binds the publication intent, but it runs after the last assertion that depends on the prior state, and its unsolicited reply id 900001 is never issued by the page.
- The AC17 caliper fixture discriminates the signed-delta implementation it names.
- The More row's new sentences: the caliper gives absolute differences on both axes (`waveform.ts:1424` to `:1425`, `page.html:3394` to `:3404`), and cornerstone 5.8.2 reads only `groups[0]` with the fixed `physicalDeltaY = 0.001` region and the `Math.min` truncation, per the plan's transcription of `ecgFromInstance.js` 108, 202 and 17.
- `use.html` chapter 15 and `README.md:355` to `:359` read against the bound, the refusal list and the controls, unchanged at close-out apart from what is listed above.

## Limitations and handoff

- AC24 (the CI `viewer-browser` run on a host with no GPU) and AC25 (the standing gates) have no receipt on this tree, and the verify ledger has no entry for trees `eb8b7f6c` or `328e0879`. Only `waveform-boundary.mjs` of the F-265 browser files was run in this pass.
- The remote-route rows rest on F-202 and F-245 by the operator's ruling and were not re-derived.
- Next owner: the coordinator or operator closes S1 in the plan's completion section, then a fresh independent pass confirms the record.
