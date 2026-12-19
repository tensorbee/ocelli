# F-328, Upstream opt-in PET stack smoothing

**Status**: approved
**Epic ref**: E17.21
**Sprint**: S54.2
**Estimate**: 1w

## Normative source, transcribed

[HLD §24](../../docs/hld/21-worker-protocol.md)

> Three roles: the main thread, N decode workers each with its own WebAssembly instance, and one render worker owning the GPUDevice and every OffscreenCanvas.

> Decode workers never touch the GPU

> the render worker never decodes.

[HLD §26](../../docs/hld/23-performance-rules.md)

> No allocation in the render loop.

[HLD §27.2](../../docs/hld/24-agent-code-standards.md)

> Every function doing pixel arithmetic needs a fixture test with hand-computed values, citing the DICOM section

D-36 defines the packaged stack's one render worker per view. This story
uses the existing CPU interpolation export and existing image-to-element
map. The command buffer and event protocol retain the existing 48-byte
event stride. The worker-to-worker frame object gains a boolean marker.

## What the specification does not cover

The packaged PET option, its presentation-scale policy and the migrated
app comparison are specified by the operator's accepted target patch at
dicom-tools commit `7715244e`, under `frontend/scripts/ocelli-pet.patch.txt`.
Use the established behavior with the current cache and worker protocol.

## Problem and reproducer

Published 0.1.1 exposes no PET interpolation option. The target disables
builds against versions other than 0.1.0 because its local patch names
their exact installed file digests. The same anonymised PT frame and
window at fitted zoom show blockier contours through the default sampler
than in the patched app.

## Scope, API and compatibility

Add `readonly petInterpolation?: "linear"` to `StackViewOptions`.
Expose the same option on `OcelliStackViewProps`. The React hook forwards
it when creating a view and treats a changed option as a view replacement.
Omission preserves current nearest sampling and the full requested
device pixel ratio. When the option is enabled, a monochrome PT frame
uses the existing linear sampler and caps its raster device pixel ratio
at 1. The compositor retains the same CSS extent and display transform.
Reject an unsupported option value with the existing option validation.
The opt-in remains per view even with a shared decode pool. The matching
0.1.1 Rust runtime exports already supply interpolation and resize.

Use modality from the staged frame's own decode metadata. Validate the
optional PT marker on both the unique decoded frame and the resident
record. Keep the u16/f32 wire selection and charge accounting introduced
by F-325. RGB remains on its colour path and CT and MR use nearest.
Do not change VOI, auto-window, clinical units, source images, target
deployment or package version in this story.

## Consumer and provider map

| Consumer / entry point | Concrete provider | Caller context / policy | Observable output |
|---|---|---|---|
| Core createStackView and React OcelliStackView | stack-view.ts and checked option keys | Immutable per-view choice, forwarded through existing React option plumbing | Unpatched installed consumer can request opt-in |
| Cold and prefetch decode | stack-decode.worker.ts | Classify trimmed staged modality once, retain each frame's own identifier | Marker follows its sample, facts, mask and VOI |
| Render, resize, cache and resident show | stack-render.worker.ts and existing CPU exports | Frame's marker and the view option select mode and raster DPR | One correctly identified presentation |
| Mask editor and application overlays | existing presented image-to-element mapping | Coordinates remain in CSS pixels at fit, pan and zoom | Same mask geometry through the matching viewport frame |

## State transitions and invariants

| Entry point | Input | Result | Refusal and preserved state |
|---|---|---|---|
| Default or opt-in view | Cold PT or non-PT | Only opted-in monochrome PT uses linear sampling | Bad mode input fails validation before creating a worker |
| Present PT, then prefetch CT or PT | Accepted cache write | Display and mode stay owned by the displayed identity | Rejected cache write leaves display and mode intact |
| Resident show and resize | Matching accepted identity | Select that frame's mode and effective DPR before publishing pixels and CSS map | A stale or mismatched frame cannot switch either mode or mapping |
| PT to CT or RGB and back | Accepted presentation | Restore nearest and full DPR for the non-PT frame | Refusal leaves the last usable presentation current |

## Ownership, commit and recovery

The decode lease owns classification. The render worker owns the current
mode, requested DPR, effective DPR and matching frame identity. Retained
frames are keyed by existing content and epoch checks. Change browser or
WASM configuration only along a valid presentation transition. A partial
resize or render failure must avoid publishing a stale view map and let
the next valid operation recover. A repeated frame and geometry retain
existing batch and resize coalescing. Independent views must retain their
own mode when one view prefetches or resizes.

## Numbered acceptance inventory

| ID | Trigger and expected behavior | Test / observation | Wrong implementation rejected | Evidence stage / owner |
|----|-------------------------------|--------------------|-------------------------------|------------------------|
| AC1 | Opt-in on monochrome PT selects linear at CSS resolution | Focused stack view and Wasm boundary suite using existing setter | Always nearest, inverting the default, or setting a global pool preference | Implementation |
| AC2 | Cold, prefetched and resident u16 and f32 frames keep the same PT identity | Decode and render worker tests with a rejected prefetch and valid retry | Switching mode on prefetch or attaching a prior frame's modality | Implementation |
| AC3 | PT to CT, MR or RGB restores the usual mode and DPR, and PT resize preserves its CSS map | Mixed-modality browser run at DPR 1 and 2 with pan, zoom and resize | Smoothing all modalities, stale mode after resize, mapping in device pixels | Integrated |
| AC4 | PT cine continues presenting without full-frame loading flashes in the matched target workload, with mask coordinates unchanged | Compare the installed candidate with the patched app using approved anonymised DICOM, resident and cold cine, fit, pan and zoom. Record requested and presented counts, latency and mask alignment | Accepting a timer tick as a presentation or silently moving a mask | Integrated / external, equipped operator host |
| AC5 | The target can build with installed Ocelli bits and the opt-in, without staging a modified dependency | Package consumer smoke or isolated integration checkout. Existing CT, MR and RGB output controls retain pixel parity | Leaving a target build patch or a workspace alias as a hidden dependency | Integrated |
| AC6 | Existing default F-322/F-325 performance criteria and image comparison still pass | Release-mode benchmark and normal sprint comparison on equipped workstation | Slowing the default path for opt-in behavior or removing judged coverage | Integrated |

## Approach

Rebase the small behavior from the recorded patch onto the published
worker protocol, rather than applying its compiled files. The render
worker already owns the CPU canvas and tells the session its CSS size and
DPR. Reuse its interpolation, resize and view-publication operations.
Do not add a new raster, copy mask geometry or recompute sample
arithmetic in TypeScript.

## Dependencies, write ownership and resources

F-307 and F-325 are complete. Coordinate Core/React package tests and
README with F-329. Run the browser and GPU cases serially. The target
checkout is used for comparison only unless the operator authorizes an
application change.

## Verification and evidence reuse

Use the reviewed anonymised target inputs and the existing image oracle.
Check the installed versions, target commit, approved Chrome and GPU, DPR,
fit/zoom and comparison arm. Preserve red and green worker assertions.
Capture matching evidence for the real browser boundary and installed
consumer before the feature gate. Keep the qualified default benchmarks
separate from opt-in measurements.

- Use the equipped Mac and its existing approved Chrome 159.0.8154.108.
  The previously approved local input directory contains PT, CT and MR.
  Capture only aggregate observations and keep inputs, frame identifiers
  and images out of Git and logs.
- Compare two isolated exports of target commit `7715244e`. Build the
  baseline with its recorded patch and original package versions. Build
  the candidate with its existing PT opt-in and the installed Core and
  Wasm tarballs. In the isolated candidate only, replace the patch step
  with staging the installed Wasm assets. Inspect installed resolution
  and integrity before starting either comparison. Use a separate packed
  React consumer to exercise the React props and hook.
- Drive the real target masking and two-pane Assurance routes at DPR 1
  and 2 over the same approved inputs and matched display state. Record
  actual frame completions and visible loading, plus target mask geometry
  at fit, pan and zoom. Use CT and MR as unchanged controls. Keep the
  nearest default on the established release-mode stack cine, memory
  and overlay benchmark workloads. Record a Mac baseline before editing
  the stack path, then run the same workload on the final candidate.

Keep the accepted frame marker boolean on the worker wire. A malformed
marker or a stale frame refuses before touching the sampler or viewport.
Cache-only accepts retain the marker with the existing content key. Only
a valid cold or resident presentation can select the sampler. Update
mode and raster configuration mirrors after their respective Wasm calls
succeed. Emit the frame and CSS transform reply only after publication.
Exercise a refused prefetch and a refused resize with a valid retry.

## Boundary and tier

- wasm-bindgen stays in ocelli-wasm.
- Rendered pixels stay in the worker and its canvas.
- Reuse existing interpolation and resize allocation policy under D-41.
- No unsafe code.
- Tiers A, B and C use the packaged CPU stack route under D-36.

## Tests

| Category | What it proves | Where |
|----------|----------------|-------|
| Worker and option | Validated configuration, modality ownership and recovery | stack-decode.worker, stack-render.worker, stack-view and React tests |
| Existing fixture | Existing linear arithmetic stays qualified | Boundary Wasm checks and DICOM PS3.3 C.11.2 presentation fixtures already governing the CPU path |
| Browser and package consumer | Transform, exact non-PT output and opt-in target behavior | Equipped paired browser workloads and package smoke |

## Parity surface covered

Appendix B STACK viewport behavior and related application overlay paths.
The PET sampling option does not change a VOI function or a transfer syntax.

## Deviations

D-36 and D-41 apply. No additional deviation identified.

## LLD impact

Update viewport and public API docs for opt-in interpolation and the
relationship between raster DPR and CSS coordinates.

## User-facing documentation impact

Document the option in the Core package guide and migration guide. Explain
the CSS-resolution behavior and the supported installed-consumer path.

## Open questions

None. The operator deferred S54.1 and opened S54.2 on the Mac. The
approved inputs and pinned patch are available. Integrated measurements
remain open until executed.
