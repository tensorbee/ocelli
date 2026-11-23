# F265 boundary browser preflight, pass 3

**0D / 0S / 2N** in the AC23 boundary observer after the pass 2 repairs. Both smells are closed in substance and checked against the product. The registration line at `bin/ocelli.sh:351` and the `GATES` description at line 70, which now names all four F-265 observers including `waveform-lifecycle.mjs`, are correct.

Reviewed composition tree `ae7f7d6ec2e90a77d0aa6fa7d794fb454663e4ac` over HEAD `6134e92edc349885c0fbb1b648f5807e101b82a8`. File `examples/folder-viewer/tests/browser/waveform-boundary.mjs`, SHA256 `6d28cfcfba477e6156378d906b1f6b78d24f713f7446342481ba6207b9627358`, 371 lines, read as the diff from the pass 2 blob I reviewed plus the surrounding code. `bin/ocelli.sh` staged SHA256 `e85b445a0cb85b9c7addb5840c0f5a7616a3f816dd695f6ae2915aa294b84668`. Author: Claude coordinator. Reviewer: Claude independent reviewer (fresh context). Source-only review, `node --check` and `eslint` clean, run by me. The receipt `results-after-review.json` and `waveform-boundary-repair-run1.log` were read, not rerun. The receipt names the 08:46 UTC debug binary with the window-list repair and page.html `646f7364...`, which is the staged page.html.

## The pass 2 repairs, checked

S1, the wrapper record. Lines 220 to 221 assert the record is exactly `{ gpu, renderRepliesBeforeInstall: 0 }`, so an `error` key or a late install fails, and `gpu` is a boolean. The run log records `gpu: true` and zero replies before install. Closed.

S2, the resize. Lines 312 to 326 change the viewport to 960 by 700, wait for a `resize` post with a drawn acknowledgement, and assert the posts since the mark are exactly one `['render', 'resize', '']`, that its payload and the reply carry no binary, and that the traces are drawn at the new extent. Lines 348 to 349 add `resize` to the pinned inbound sequence and pin the whole non-`ecg-view` outbound sequence `stage, show, resize, release, stage, show` with their transfer lists. Against the product: `remoteSendWaveformResize` posts `{ kind: "resize", id, generation, intent, frame, width, height, dpr, view }` with no transfer list (page.html 2953 to 2954) and the render worker answers with plain fields at 967, so the pins are what the code does and the run log's thirteen render posts and fifteen render replies are the only sequences the assertions admit. Closed.

N1 from pass 2, the debug viewer, is recorded in the receipt's `binary` field. Carried.

## N1. A `gpu: false` host makes the observed count trivially zero

Line 221 admits `gpu: false`. On such a host no adapter can be requested from any call site, so a wrong implementation would surface as a failed display rather than as a count, and the report line carries the boolean so a reader can tell the two cases apart. Worth one sentence in the comment at 113 to 119.

## N2. The receipt is against a debug viewer, the gate runs release

Carried from passes 1 and 2, now recorded in the receipt.

## What holds

Everything held in pass 2 still holds, the resize is observed as the one further message kind on the route in both directions, and the whole-run transfer multiset at 352 is unchanged by it, which is the AC12 claim for a rebind. The AC23 row is observed for one spawn across two displays and a resize, with the adapter clause observed for every call site in the render realm and the armed browser control stated as absent from the tree.
