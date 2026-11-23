# F265 painters browser preflight, pass 2

**0D / 0S / 2N** in the local-route AC20 painters observer together with the product repair it now depends on and the plan clarification that rules on pass 1's D1. The observer repairs are sound, the two page.html hunks do what the clarification says and nothing else, and the two nits are in the clarification's wording. The registration line at `bin/ocelli.sh:353` is correct.

Reviewed composition tree `ae7f7d6ec2e90a77d0aa6fa7d794fb454663e4ac` over HEAD `6134e92edc349885c0fbb1b648f5807e101b82a8`. Observer `examples/folder-viewer/tests/browser/waveform-painters.mjs`, SHA256 `cc8664df322704fdab5c1bb5e8942e628e644e6418da7d04d1b436565a192532`, 168 lines, read as the diff from the pass 1 blob plus surrounding code. Product `examples/folder-viewer/src/page.html`, SHA256 `646f736441ca90139c91d162f8e7f5beb79a62a159b003c6df337235b5093717`, read as the two hunks of the diff from the pass 1 tree plus every caller of `syncWindowList`. Clarification: the section "Coordinator window-list clarification" at the end of `/Users/atulsharma/Documents/projects/tensorbee/ocelli/.claude/plans/F-265-design.md`. Author: Claude coordinator. Reviewer: Claude independent reviewer (fresh context). Source-only review, `node --check` and `eslint` clean, run by me. The receipt `results-after-review.json` and both repair run logs were read, not rerun.

## The clarification

The ruling is the honest form of the clause. A window-list refusal is a row click, and over a waveform there is no row, so the observable is the empty list plus the one named sentence in the note, with the number keys keeping the status-line refusal. That matches AC20's wrong implementation "a field that never clears" and Scope's "one named sentence each". Two wording nits below. It changes no tolerance and no operator decision, as it says.

## The product repair, as product code

Hunk one, `syncWindowList` (page.html 7623 to 7629). After the remote branch, `if (vp && vp.signalDisplayed)` empties the list, resets `windowListSig` and writes the sentence. The reset is load-bearing: without it the image's later sync would compute a signature equal to the pre-waveform one and return early with the list still empty. `vp` is `activeViewport()`, so the branch can only describe the active cell. A waveform drawing in an inactive cell never reaches it, and when that cell becomes active, `syncControls` at 10777 to 10803, called on activation and image changes (1911, 7401, 7410, 7511, 10758), syncs the list from the new active viewport and takes the branch then. The other callers at 5072, 5713 and 5814 are guarded by `vp.cell === activeCell` or `active` and so cannot sync an inactive cell's list either. The remote branch stays first, so a cell a remote frame owns keeps its own note. Nothing else reads `windowListSig`. The branch returns before `currentImage`, so the image path's `windowRows` is never asked about a waveform, which is the behaviour pass 1 found.

Hunk two, `drawSignal` (5655 to 5658). One `syncWindowList()` on the first successful draw when `vp === activeViewport()`. The receipt's repair run 1 shows why: the selection synced the list while `signalDisplayed` was still false, so the image sentence stood until something else synced. The guard on `!owner.readyDone` keeps it to one call per load, and the active-viewport guard keeps an inactive cell's first draw from touching the active cell's list, which is the case the coordinator asked about and it is handled. A later activation is covered by `syncControls`. The call runs inside the animation-frame draw and does one DOM rebuild per load, which is not a per-frame allocation.

Showing the image again: `retireSignal` clears `signalDisplayed`, the image show path calls `syncWindowList` through 5713 and `syncControls`, the signature was reset, so the list rebuilds. The observer's `after` deep-equal at 156 observes exactly that.

## The observer repairs, checked

S1 of pass 1: line 111 asserts both toggles start active, and lines 112 to 117 read every painter after each single click, so a painter written on activation is caught whichever state a profile starts in. Closed. D1 of pass 1: line 127 asserts the note is exactly "Not available on a waveform.", which repair run 1 shows failing against the image sentence before hunk two landed, so the assertion is proved live against the product. Closed. N1: key 0 is labelled the fit route at 135 and in the comment at 121 to 124. Closed. N2: folded into the note assertion. Closed. S2 of pass 1, a toggle left off through the switch, was not taken up and stands as a recommendation only, since the restored state by reading follows the live globals at 7174 and 7299.

## N1. The clarification cites "Scope item 2"

The controls list at plan lines 1313 to 1316 sits under item 4, "The local route", at 1271, not item 2, "The `WFM1` record", at 1115.

## N2. The clarification describes the pre-repair product as if it were already the ruling

"`syncWindowList` offers rows for the current image only, and a waveform is not one" reads as a description of standing behaviour. Before hunk one the waveform fell through to the image path and the note carried "This image has no window to set.", which is what pass 1 found and what the repair changes. One sentence saying the branch was added for this would keep the record straight.

## What holds

Everything in pass 1's "what holds" still holds, and the window-list clause is now observed with a plan-approved sentence that the product writes from a guarded branch rather than by accident of the image path. The restoration deep-equal continues to cover the rebuilt list.
