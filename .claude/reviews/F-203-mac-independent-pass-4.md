# F-203 independent review pass 4

Verdict requires changes. One new defect, zero smells and zero nitpicks. The four pass 3 findings cleared.

Frozen worker HEAD `372e748c18eec02f9dbc64b9d9aea2821e3f4699` and copied index tree `38e782858bbd5c28e02f8c292d30e16070897f15` matched the tracked worktree. Applied the staged patch with SHA-256 `8aaef8d85e85ae8134728be4cd83f161cf87b885b849c4b3b3ef534a80d793c6` to its archive in `/private/tmp/ocelli-f203-pass4.er2LE7`. The page blob was `835f9de656fe2f832c0edcfada976a1ec6023180` and the MPR browser test blob was `e89f4421cf1a5c88489b44381e96cd3dfbc4814a`.

## D7. A refused remote scrub leaves the thumb on the undrawn index

The public range input updates its thumb before its input callback calls `showIndex` at `examples/folder-viewer/src/page.html:5329`. An incomplete slab at the requested edge is a normal refusal when the displayed slab has positive thickness. The callback at line 19231 restores the held viewport model through `volumeRefusalRestore` at line 18284. That restore omits the remote range. The matching presentation path normally refreshes the range, but the failed draw never emits that presentation. The user sees the held plane and its correct counter with the thumb still at the refused position. Repeating the same range action can lose the input change because the thumb is already there.

The independent `review-remote-scrub-refusal.mjs` probe executed the actual input callback, `showIndex`, `volumeSlabReply` and `volumeRefusalRestore` with a shown remote sagittal slab at index 8 of 32. A range input to 0 followed by a newest `slab-incomplete` reply restored model index 8 and left the counter at 9 / 32 plane. The thumb stayed at 0. Exit 1. An in-memory trial that resynced the remote range when restoring the active shown plane put the thumb back at 8 and exited 0. Confirm that a background cell never writes the active scrubber and that a new valid input still reaches its physical plane.

## Pass 3 finding dispositions

- D3 cleared. The independent page and provider composition held inventory while actual Back opened the studies panel and rendered its row. The displayed owner and held inventory both kept live signals. Inventory then reached the expected terminal response instead of aborting. The changed provider test also exercises both arrival orders, queued cancellation and teardown under the common two-operation cap.
- D4 cleared. Sequence 1's refusal while sequence 2 was pending kept axial mode and generation 9 for both actual slab and plane callbacks. The tracked page controls also prove the subsequent valid presentation and newest refusal rollback.
- D5 cleared on valid presentation. The independent selected secondary sagittal probe showed enabled range 0 through 31, value 8 and 9 / 32 plane. The worker's actual MPR receipt also exercised the secondary cell with the physical scrubber. D7 covers the refused branch missing from those success cases.
- D6 cleared. The original upload probe used the actual release volume WASM and compiled bulk helper. A genuine earlier status 2, then malformed identity 2..25.1, returned current status 68 and ticket 0. Exit 0. Verified the volume WASM SHA-256 `cc5172fe543a0332d04e8e49006eac48f4d5ce40f6995208d145ab1bc06ead08`. Source inspection also found that framing and length failures now record their own default refusal.

All 335 focused Vitest cases passed in the frozen source, including the independent composition and exact provider, page remote and page volume tests. The focused thickness edit mutation still distinguished the live draft from the previous committed 10. The author's separate built boundary receipt passed 27 cases and the MPR command exited zero. Browser, corpus and feature profile were outside this independent rerun. The frozen copy retains the productive probe and trial. No staged or tracked worker files were changed during review.
