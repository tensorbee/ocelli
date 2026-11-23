# F265 lifecycle browser preflight, pass 2

**0D / 0S / 2N** in the AC21 both-route lifecycle observer after the pass 1 repairs. The defect and both smells are closed in substance, and the author's correction of my pass 1 S1 suggestion is right, verified against the source below. The registration line at `bin/ocelli.sh:354` is unchanged and correct.

Reviewed composition tree `512b29089fb6076a821c972ea48cd73cee8457e9` over HEAD `6134e92edc349885c0fbb1b648f5807e101b82a8`. File `examples/folder-viewer/tests/browser/waveform-lifecycle.mjs`, SHA256 `eb44a80ac2ba7999c580c3323b460198ee2e0088d73f49c79bfccd9c49b44b37`, read as the diff from the pass 1 blob plus the surrounding code. The only other change between the two trees is the geometry observer. Author: Claude coordinator. Reviewer: Claude independent reviewer (fresh context). Source-only review, `node --check` and `eslint` clean, run by me. The receipt `results-after-review.json` and both pass 2 run logs were read, not rerun.

## The pass 1 repairs, checked

D1, the local discard. The relay now records `clientAborted` when the held response's socket closes before the gate opens (lines 62 to 68 and 79 to 82), the observer polls that flag after the series switch and asserts it true (263 to 265), the fixed sleep is gone, and the comment at 258 to 262 names the abort as the mechanism. The run 2 log carries both `localAbortObserved: true` and the relay's "socket hang up" for the forwarded POST, which is the client-side close seen from the other end. Against the product, the image show path's `retireSignal` aborts the pending request at 5474, so the observation is what the code does. Closed. The `current()` guards after the body is read remain covered by reading only, as the pass 1 report said they would.

S1, the decision point. Lines 179 to 185 assert decode `['stage', 'release']` and render `['stage']` after Show local. My pass 1 suggestion of `['stage', 'release']` for render was wrong about timing and the author's reading is correct, verified here: `remoteReleaseRender` returns unless `owner.renderGeneration` is a safe integer, and that field is null until the render stage reply lands, so no render release can be posted at Show local time while the stage is held. `remoteShutdownOwner` keeps the `stageRender` pending entry (the cohort shutdown comment and the loop that deletes every kind but `stageDecode`, `stageRender` and `resize`), and `remoteRenderStageReply` records the generation first and then, under `!remoteStillOwner`, calls `remoteReleaseRender`, which is the deferred release. The pass 2 run 1 log shows the author's first pin failing on exactly this and being corrected from the source, which is the right order. Closed.

S2, Display again during the hold. Lines 186 to 215 re-select the instance and press Display before the hold releases, then assert one pair with none dead, render `['stage', 'stage', 'release', 'show', 'ecg-view']`, decode `['stage', 'release', 'stage', 'decode']`, published exactly `['waveform', 'ecg-view']`, three traces drawn and the asset fetched once. That sequence is the reading in pass 1's S2 made observable: the old stage answers first and its finalizer posts `release` for generation 1, then the new stage answers and leads to `show` and the draw, and the single publication pair proves the first attempt never drew. The decode sequence shows the second stage carried the body alone and the first attempt's decode release went out once. Closed.

## N1. The duplicate release still exercises the empty path

Carried from pass 1. The sharper variant, a second click during the first release's RPCs, is inert by reading because `remoteOwner` is nulled synchronously.

## N2. The receipt is against a debug viewer, the gate runs release

As for the sibling observers.

## Lifecycle challenged this pass

A source switch to the synthetic source, rather than Show local, during the held remote Display. AC21 says "A source switch during a pending load", and the file's switch is the Show local button. By reading, `openSynthetic` calls `remoteRelease()` as its first statement, which is the same function the Show local handler calls at 3750, so the discard path is identical and the file's observation covers it. Holds, no finding.

## What holds

Everything in pass 1's "what holds" still holds, the remote discard is now observed at the page's decision point as well as at the surface, and the local discard names and observes its mechanism instead of timing a response that never arrives. The AC21 held-load clause is observed on both routes, with the one combination that could duplicate a surface now driven.

The reworded clarification at the end of the plan now reads correctly: it cites Scope item 4, the local route's image controls list, states that the product previously showed "This image has no window to set." over a waveform, and names the guarded `syncWindowList` branch and the first-draw sync as the additions.
