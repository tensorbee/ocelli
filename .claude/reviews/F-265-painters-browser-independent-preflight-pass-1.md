# F265 painters browser preflight

**1D / 2S / 2N** in the local-route AC20 painters observer. The one defect is an expectation rewritten to match the product after the plan-derived form failed, in the one place where the plan and the product disagree. The painter-off, refusal-with-held-state and exact-restoration observations hold. The registration line at `bin/ocelli.sh:353` is correct.

Reviewed composition tree `c2976db494b0fe4eeb7c603829b9d8143fccf470` over HEAD `6134e92edc349885c0fbb1b648f5807e101b82a8`. File `examples/folder-viewer/tests/browser/waveform-painters.mjs`, SHA256 `e48ac059ead73a5ca2540b050c5843dd4ec9394b2c7a39474d9512f4cdeb424f`, 163 lines. Author: Claude coordinator. Reviewer: Claude independent reviewer (fresh context). Source-only review, `node --check` and `eslint` clean, run by me. No browser or build work and no tree touched. The receipt at `/private/tmp/F265-claude-painters-browser/results.json` and its three run logs were read, not rerun. Run 3 executed before the registration edit with a byte-identical observer, as the receipt says.

Specification read first: F-265 AC20 at `.claude/plans/F-265-design.md:1552`, and the control list at 1313 to 1318, "window level drag, presets, window list, invert, reset, rotate, flip, one to one, cine, measure, region window, marks and annotations, 'Not available on a waveform.'" Product read: page.html `paintOverlays` 7153 to 7171, `paintScale` 7263 to 7268, `paintEdges` 7288 to 7296, `renderInk` 8992 to 8996, `clearLine` 11002 to 11005, `syncWindowList` 7612 to 7656, `windowRows` 7585 onward, `chooseRow` 7659 to 7660, the key handler at 9967 to 9972, and the toggle handlers at 3848 to 3851 and 3863 to 3866. The sibling `waveform.mjs` at 203 to 220 covers the invert, rotate, flip, one to one, play, tool and key-image refusals, so this file's scope is the painters, the overlay toggles and the preset routes, and the report is bounded to that.

## D1. The window-list expectation is the product's, not the plan's

Line 121 asserts `during.windows` is `[]` with the comment at 117 to 118, "The window list offers no row at all over a waveform, so no preset button exists to press". Line 122 reads `#window-note` and line 153 only reports it. The receipt's history says run 1 "assumed a window-list button exists over a waveform, the list is empty there, product not at fault", and the assertion was then rewritten to the observed emptiness.

Plan sentence violated: Scope item at 1313 to 1316, the window list is among the controls that "refuse while the field is true, one named sentence each on the status line", and AC20, "presets ... each refuse with their named sentence". The product's emptiness is not a waveform refusal. `windowRows` at 7587 blocks rows because the waveform's `info.monochrome` is false, the same branch a colour or non-monochrome image takes, and `syncWindowList` at 7647 to 7650 then writes the image sentence "This image has no window to set.", which the run 3 log records verbatim over the waveform. The observer therefore passes a product that treats a waveform as a window-less image rather than one that refuses the window list as the plan says, and it pins that behaviour as the expectation.

Concrete wrong implementation that passes: the current one, and any future one where a modality with presets reaches the list disabled with the image note, since the file asserts emptiness and reads the note without asserting it. The wrong implementation the plan names, "a window applied to samples", is excluded only by the number-key route at 128 to 143, not by the list.

Fix: assert the note's text to a sentence the plan approves, either "Not available on a waveform." or a waveform-specific sentence recorded as a deviation, and until the coordinator rules, state in the handoff that the window-list refusal clause of AC20 is unobserved because the list is empty for the image reason. The file must not carry the image sentence as a passing observation.

## S1. The toggle check depends on an initial state it does not assert

Lines 111 to 115 click each overlay toggle twice and read the painters once, after the second click. The toggles start active in the markup at page.html 826 to 827, so the second click re-activates and a painter that wrote on activation would be caught. The file captures `before.toggles` at 94 and compares at 116 but never asserts it is `[true, true]`. The viewer persists preferences (`preferences.mjs`), so a profile that starts the toggles off makes the first click the activation and the second the hide, and the intermediate write is never observed. Plan sentence: AC20, "the corners, scale, edges, ref lines and ink are not written". Concrete wrong implementation that passes under that start state: `paintOverlays` writing the corners when `showCorners` turns true without the `vp.signalDisplayed` guard at 7158. Assert `before.toggles` deep-equals `[true, true]` and read the painters after each click.

## S2. A toggle flipped during the waveform is not carried into the restoration

The lifecycle combination I challenged: turn corners off while the waveform shows, then show the image. AC20 says "showing an image in the cell restores every painter", and the restored state must follow the toggle as it now stands, not as it stood before the waveform. By reading, `paintOverlays` at 7174 reads the global `showCorners` once the field is false, and the handler at 3849 flips the global regardless of what the active cell shows, so the restored corners would be hidden and the scale hidden with them. It holds. The file restores the toggles to their original state at 112 before switching, so the combination is never driven, and the `after` deep-equal at 151 could not tell a restoration that reinstates a stale toggle from one that reads the live one. Leave one toggle off through the switch and assert the restored corners and scale are hidden while the edges are shown, then restore it.

## N1. "number key 0" is the fit route, not a preset route

Lines 118 to 119, 130 and the log line call the two keys "the only other preset route". Key 0 reaches `fitView` at page.html 9970 to 9972, not `chooseRow`. The refusal observed is real and the held-state checks are right, but the comment misnames what it exercises. Say "key 1, the preset row route, and key 0, the fit route".

## N2. The window note is reported, not asserted

Line 122 and 153. Folded into D1's fix.

## What holds

The `painters()` snapshot at 61 to 73 reads computed visibility, text, display, ink child count, refs display, the window list and the toggle classes, which is what the row asks, "reading computed visibility". The pre-waveform guard at 97 to 101 proves the CT drives every painter, so the later absence is a guard and not an image with nothing to show, and the restored values in the run 3 log are the fixture's own: "Painter, Synthetic", edges R L A P from the identity orientation, and the 2 mm scale bar from the 1 by 1 mm spacing over a 4 by 4 image. The number-key refusals compare the whole bitmap, the view JSON, the owner identity and the image state tuple against the held values, and the status text to the exact sentence, so a refusal that changed anything fails. The restoration at 151 is a deep-equal of the entire snapshot, so a field that never clears fails. Runs 1 and 2 in the receipt were author-side setup faults, the second a hover intercepted by the ink overlay, corrected without touching the product.

No acceptance of AC20's window-list clause is granted until D1 is ruled on, since the product's current behaviour there is the image path and the observer currently blesses it.
