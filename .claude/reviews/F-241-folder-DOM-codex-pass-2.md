# F-241 Folder DOM integration review pass 2

Result: 2 defects, 0 smaller issues, 0 nitpicks. Revision required.

Reviewer: Codex root. Author: Codex review_folder_route. Reviewed e5c6b5ca2fdb0543f3556ef14ea09bbab8eb4b83 over initial696a. D1 through D6 and S1 from pass1 are closed. Inspector markup and default colour descriptions, explicit F-242 refusal, stale response cancellation and note-reader cancellation, bounded recovery, common live adoption and unavailable count wording have actual-inline-function controls.

## D7, auxiliary tiles precede and lose to foreground production

showIndex starts an auxiliary tile turn before the explicit main turn. The correct foreground priority cancels it. No subsequent qualified tile turn establishes the visible grid. Painting the hidden main canvas is insufficient for grid publication and cine advancement. Prepare foreground first, write and qualify visible tile0 before common identity adoption, then await the remaining sequential tile turn before declaring cine success. A failed first tile retains the prior identity, readout, labels and window. Window trials commit only after that visible first write.

## D8, final consumers omit their operation's native identity

A native FileId can change at a promise continuation after the lower consumer checks it. A still-live main, trial, live, tile, thumbnail or prefetch consumer can then adopt or cache that old raster. Capture the existing operation transport scalar and compare it immediately before each final use. Do not mutate a shared raster to attach request ownership. Completed held-only thumbnail cache entries may remain displayable across native eviction, but a changed File cannot be republished.

No browser playback or performance acceptance is supplied by this source review.
