# F-249 design independent confirmation, Codex pass 2

Reviewed SHA-256: `da8747b208b3d9c71ac813edd1ef50dfc593faf9047a844185e473cb2e8d4914`. Product base: `0f6e455843abd6e35ed82b0da1fd1242adba009a`.
Result: revisions required. Counts: 1 defect, 1 smell, 2 nitpicks.

## Remaining defect

D1 is partially closed. PixelValueLengths now supplies three independent tag-keyed lengths, both helpers use plural names, and the F-250 frozen contract has the new API. Different OF and OD lengths cannot be accidentally substituted for one another. However the small-value local/remote rule still conflicts with compatibility. Existing dataset_text special-cases only ordinary Pixel Data and gives small OF and OD numeric text through element.to_str, with a byte note only above64 bytes. The new concrete paragraph at 880 to 891 requires emptied floating elements to retain bulk and their original-length note, and says all-None computes the note as on the local route. Those statements cannot preserve the existing numeric text under64 bytes after the values have been discarded. AC8 still requires the existing four keys' meanings and unchanged local behavior.

Choose the floating row rule explicitly. The straightforward repair is that all three pixel tags always emit byte-count notes on both routes, including small floating values, and AC8 names the intentional small-OF/OD text compatibility exception. Alternatively retain the small floating values so their former text remains derivable. Add explicit OF and OD fixtures below and above64 bytes to the numbered equality inventory, including different tag-specific lengths, not merely a unit fixture of unspecified different lengths. The old pixel_len-is-Some scope sentence and single-usize ownership budget at 1121 must also become the actual three-field carrier and its size. These are remaining portions of pass1 D1 rather than a new API requirement.

## Smell

S1, scope the new trap guard to the remote branch and its source generation. The new page-owned remoteHeadersTrapped flag is described as checked before posting anything in openHeaders. The next paragraph says the local request path is unchanged. With a trapped remote cell and a separate active local cell, an unconditional early flag check could block local Headers too. Place the check after choosing the active remote branch and matching its source generation. Add the adjacent browser control: trap a remote source, activate the still-valid local cell, open local Headers successfully, return to the remote cell and assert no worker post plus D6. Preserve pending-headerToken cancellation and fresh restage recovery. This is a boundary clarification around the repaired pass1 D3, not a request to reopen worker-side trap handling.

## Nitpicks

N1, the new Open questions introduction correctly states operator authorization and labels earlier options historical, so pass1 D4's authorization blocker is closed. The next subheading still says Needing the operator and the old decision-owner sentence says at approval. Replace those remnants with Answered historical alternatives to keep the delivery state unambiguous.

N2, the new implementation-evidence summary includes AC17's remote half. The retained historical deferral paragraph still omits it. Add AC17 there too or remove the obsolete list. This is pass1 N1's last remaining occurrence.

## Closed findings and evidence

Pass1 D2 is closed. Scope and Approach explicitly require metadata to refresh facts offset68 from the live parse-helper counter after the walk and before returning. Thus a metadata-only reparse mutation can no longer leave the observed record at the last decode's count. The worker still copies the actual wasm record rather than its per-frame JavaScript facts copy. Stage-only Rust observation names the helper count.

Pass1 D3 is substantively closed by the page-owned flag, guard, local pending-request resolution, defensive worker refusal and recovery after fresh respawn/stage. S1 above records the adjacent mixed-source placement concern.

Read every original finding and adjacent public APIs, row rule, memory ownership, trap route, counter publication, AC8/9/10/16/17, frozen F-250 contract and operator history. Existing preview.rs:4328 to 4370 establishes the small-floating compatibility distinction. Record publication reasoning was rechecked against F-202's write-per-decode record contract. Bound arithmetic is unchanged at36,541,144 bytes and remains a static output bound, not a runtime allocation measurement.

No product tests, browser trap probes, wasm builds, size accepts or gates ran. No patient data or F-273 plan was opened. No product or plan files were edited, staged or committed. No operator decision is needed for these design repairs.
