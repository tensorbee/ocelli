# F-279 browser controls independent review, pass1

Verdict: 0 defects, 0 smells, 0 nitpicks in this bounded harness slice. No executed browser or feature acceptance is supplied by this review.

Reviewed immutable `23d2b94e85a17483b450970099a25e14b5eee6d9` against `b1ddfe368f74a3b28b192624478098e616a9460d`, using Git objects in the isolated region-review worktree. Exactly two paths change: browser/window.mjs and browser/colour.mjs. Read the full new observers/checkers and their existing fixture, settlement, request identity, cleanup and consumed-preview/physical-paint helpers. Later live documentation or implementation edits are excluded.

## AC1 linked region provenance

The observer uses actual layout, series drag, second-cell ArrowDown and window-link controls. It verifies link aria state, keeps ct-0 in the source and selects distinct ct-1 in the target, and uses activeHeldTuple to qualify the actual source file id/frame0 before the real region pointer drag. Its request/response listeners precede the drag and correlate the response by the same Request object matching POST/path/file/frame. No neighbor prefetch can satisfy that /region tuple.

Afterward it requires both committed numeric overrides and idle main pumps, then reads each actual source identity, fault, corner and physical grayscale samples. The checker requires two cells, distinct expected files, frame0, LINEAR, exact center-380/width840, source region and target manual provenance and labels. HU-800/40 clamp to0/255 under this region window, unlike the initial0/128 display. Consequently an unchanged source/target canvas, a copied region label, skipped copy or wrong selected image cannot pass. The existing source tuple helper throws if setup selected another CT image. No test directly calls copyWindow or mutates the product overrides.

## AC8 undrawable refusal

The synthetic writer preserves existing defaults and adds explicit photometric/sample parameters. The new fixture keeps the first32x32 monochrome file valid and makes the second RGB with one sample, the approved scanner-rejection case. A real first paint is qualified through settleHeld's expected corner and both actual pixel values before selection changes. The observer then requires scanner false/false plus retained32x32 image dimensions on ct-1. It does not alter scanner results or substitute an artificial applyRegion call.

The real tool click and imageToClient pointer sequence must produce an armed wlregion draft with both endpoints before mouseup. The checker rejects a sentence already present before that drag, requires the exact new sentence, unchanged image and raw choice counter and zero /region requests. This distinguishes a silent guard, wrong drawable classification, an unarmed drag and a bump-before-refusal. The observer's post-mouseup wait fails normally on timeout. The scenario remains an actual UI reachability obligation until executed, rather than assuming retained dimensions guarantee a drag.

## AC2 consumed response to physical paint

The existing colour fetch instrument gains /region observations. It calls the original fetch, records id/frame/rectangle/generation/status and wraps that returned Response's original json method with Reflect.apply and its original receiver. consumed becomes true only after actual JSON resolves to the page caller. There is no independent response-reading task or fulfilled fake region response.

The observer starts after the existing openFixture witness has qualified the2x2 RGB source. It captures current held file id, frame0, generation and region observation floor, then uses the real tool and pointer drag. It requires one matching source request, status200, consumed JSON and exact literal18.596/117.65/count4. The finite rectangle bounds encompass exactly all four declared centres and exclude wrong-row or partial-region setups.

The existing waitColourPaint helper requires a new consumed preview after the checkpoint, matching current source id, frame, generation, exact numeric window, preset and inversion. It checks successful status, three channels and exact consumed bytes. Its paint serial is captured after that buffer consumption, and a later putImageData on the target cell plus exact full backing RGBA is required. Here the new expected window and bytes differ from the freshly qualified initial display, so stale pixels or an initial request cannot satisfy the chain. The additional preview census must be nonempty and pins LINEAR/no-preset/no-invert. Source override, visible region label and absence of fault are also checked. Literal bytes `[0,4,30,255,212,82]` repeated match the independently specified RGB arrangement and approved LINEAR hand values. This review does not derive them from candidate output.

Reopening the fixture before the pre-existing ROI control restores that control's initial state. Existing colour cases, corrupt-reply negative and F274 held request controls remain registered and unchanged. The old measurement control's separately owned response wait is pre-existing, not introduced as a new AC2 barrier.

## Ownership, registration and limits

New window observations each own a browser and use primary-preserving heldCleanup on failure. The colour observer now preserves its primary failure if browser close also fails and treats close failure as failure on an otherwise successful run. New fetch/JSON instrumentation creates no route gate, timer or external promise that could remain suspended after browser close. All newly added waits are awaited and no timeout is swallowed. Window main owns/removes the new temporary fixture directory and runs both checkers. Colour main actually invokes the new control in its normal flow.

The pre-existing viewer-process wrapper still stops each process in finally, and the previously reviewed F274 admission/terminal helpers are untouched. This review identifies no regression in their source but supplies no new execution result for them. Original syntax checks in the author receipt are syntax evidence only. Matched binary, real library imports, actual scanner/UI behavior, request headers, physical gold and all adjacent suites must still be established by root's independent actual runs. No browser execution, Cargo/native build, security/guard, acquisition, memory/performance task or tracked edit was performed by this reviewer. No feature completion or merge authorization is inferred.
