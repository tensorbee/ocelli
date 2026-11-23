# F-265 and F-202 latest union independent review

Result: 0 defects, 0 smells, 0 nitpicks. The frozen composition is approvable for the coordinator's combined functional checks. This is not whole-story or runtime acceptance.

Reviewed immutable tree `ac5bc856f8dc388ac000d22b9a1acb2219764653` with explicit base `c1ac768ac1f4c2ec3946fb2a670aa831de561009`, F-265 parent `034cb5ddf110275d603ec0fc0090a4aa52914273` and F-202 parent `aac16637b9f3ae457cb65fb44fb8c18a1af5ffce`. Read `/private/tmp/F265-F202-latest-composition-preparation/preparation.json` and compared exact Git objects, not live writer files.

## Entry preservation

Independently enumerated mode/blob/path entries in all four trees. Confirmed2932 identical entries,12 F-265-only entries,22 F-202-only entries and3 two-sided entries. Every identical and one-sided entry in the union exactly equals its required parent entry. There are no unintended additions, deletions, mode changes or blob substitutions in those classes. Thus separately reviewed native aspect, wire, workers, frame transaction hook, local waveform controls, native waveform routes, charged ownership and tests retain their full parent content, rather than selected file versions.

The three two-sided merged blobs are:

| Path | Union blob |
| --- | --- |
| `crates/ocelli-dicom/src/lib.rs` | `348bfe6ffbbab6c944976e524d0047a81746f287` |
| `examples/folder-viewer/src/preview.rs` | `4f9f5cac72fff610e28fcfe7792c6008b5efc447` |
| `examples/folder-viewer/src/page.html` | `0382aad02b4b9c337b6d279994fac86c0395bfb3` |

## Divergent-path review

The DICOM library merge adds both independent module declarations and exports. F-265's waveform storage classification/native reader/wire exports and F-202's strict display aspect provider/status/source exports remain intact. No dependency or provider relocation is lost or duplicated.

The preview merge retains F-265's metadata-only waveform classification and its complete synthetic classification test, followed by F-202's complete legacy spacing policy test. The latter still distinguishes Pixel resolver empty-component filtering from the top-level reader and retains the corrected DS-versus-LO expectations. Comparing against each parent shows the other parent's additions without changing the retained production readers or either test body.

The page merge retains F-202's optional frame discriminator in the commands batch and its first-activation one-to-one retirement. It retains F-265's waveform declaration, shared providers, controls and lifecycle guards. The sole manual policy combination is `fitView` at page.html:6576. Ordinary calls still refuse while a local waveform is displayed and still use the normal remote user-intent gate plus linked zoom propagation. Only `showRemoteFrame` at :2794 supplies `{ remoteActivation: true, propagate: false }`. Its call occurs before the remote flag and only on first activation of a cell whose former local mode is one-to-one. The toolbar and keyboard callers do not supply this bypass. The internal call therefore neither cancels pending Display through `remoteLocalAction` nor copies zoom into another cell. Free cameras are unchanged, and window, rotation and flip state are not overwritten by this merge.

## Cross-feature lifecycle and publication

On first remote activation, `remotePrepareActivation` at :2076 invokes `retireSignal(vp, true)`. This advances the signal epoch, aborts/cancels an outstanding waveform request, resolves unfinished readiness false, cancels queued signal RAF and clears capture, input UI, caliper and overlay authority. Retaining an existing prepared owner does not retain input eligibility. Remote ownership independently makes `signalCurrent` false, so neither old signal callbacks nor newly attempted local signal draws can overwrite the remote canvas. Existing local window transactions are retired through the preserved window-choice increment as well.

For the combined one-mode plus held-waveform case, the internal Fit changes only the local mode to fit. `layoutViewport` sees the waveform owner and uses its signal path rather than image geometry. Any signal RAF it queues before activation is immediately cancelled by `remotePrepareActivation` after the remote flag is set. The waveform's independent time/amplitude view is not rewritten. In external Fit, the waveform refusal remains ahead of both mode mutation and remote cancellation.

On Show local, `remoteRelease` at :1874 clears the remote owner/flag before restoring local layout. The retained waveform's source, posted ID, index, load token, open/changed-file and hidden-cell guards must all qualify before drawing. Its existing held path avoids another fetch/parse/prepare. Changed source identity falls through the normal replacement path instead of reviving an old record. A cancelled request before preparation cannot later parse/adopt a record because both request identity and epoch were retired. A prepared-but-unpainted owner has its prior readiness settled false, with any later local draw independently requalified under current ownership.

Local painter guards remain intact: `commitLabels`, overlays, edges, ink, image readout and related image paths check remote or displayed-waveform ownership as appropriate. Signal controls reject a remote-owned source through `signalInputOwner`. remote activation clears their UI, and local return rebuilds them with the current epoch. The hidden-cell repair still retires pending first draw while retaining only a strictly qualified committed record and rebinding its load token. It does not create a hidden-input bypass. Source open/reset/pagehide retirement paths remain present.

The parent controls include actual remote activation cancellation before waveform record preparation and actual Show local/showIndex restoration of a committed waveform without refetch. F-202's parent controls separately cover AC35 first activation, free-camera preservation and ordinary Fit gating/propagation. These files are preserved verbatim by entry accounting. Their prior successful receipts are not executions of this composed tree. Additional combined actual-function/browser checks belong to the coordinator, especially the one-mode waveform activation case.

Read-only immutable source review and tree-entry accounting only. No product, worktree, canonical or isolated index mutations. No builds, tests, native, browser, security, performance, measurement, GLM or nested-agent execution. Only this requested review report was written.
