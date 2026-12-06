# F-257, Prior-study search and side-by-side reading in the showcase

**Status**: approved
**Epic ref**: E38.52
**Sprint**: S50
**Estimate**: 4w

Scheduling and one-viewer scope were authorized by the operator on 2026-11-08.
The estimate is a provisional lead engineering estimate. The implementation
design below records the scope and acceptance conditions.

## Normative source, transcribed

`docs/hld/05-rendering.md`, section7:

```text
**Two capability tiers, one codebase.** Tier A is WebGPU: compute shaders, storage buffers, 3D textures to 2048. Tier B is WebGL2 through wgpu's downlevel profile: fragment shaders only, no compute, no storage buffers, a conservative 3D-texture floor of 256. Every feature declares the tier it needs; the tier resolves once at startup.
```

`docs/hld/23-performance-rules.md`, section26:

> No allocation in the render loop.
> One queue.submit() per frame.
> Prefer a uniform update to a texture update. Window/level is thirty-two bytes, not a re-upload.
> Batch pointer events into one command buffer per animation frame. Never cross the boundary per event.
> Measure with the benchmark harness before optimising anything. The intuitions that work in JavaScript do not transfer.

`docs/hld/B-parity-surface.md`, AppendixB, relevant capability families:

> | Viewport types | 12 | STACK, ORTHOGRAPHIC, PERSPECTIVE, VOLUME_3D, PLANAR, VIDEO, WHOLE_SLIDE, ECG and \_NEXT variants |
> | Tool classes | ~63 | 26 annotation, 12 segmentation, 25 manipulation and utility |
> | Blend modes | 5 | Composite, MIP, MinIP, average, labelmap edge projection |
> | Segmentation representations | 3 | Labelmap, contour, surface |
> | Adapters | 4 | SR TID 1500, SEG, RTSTRUCT, parametric map |

D-11 pins actual parity to cornerstone3D 5.8.2 rather than the nonexistent
version in the imported appendix. D-07 and F-X005 permit honest CPU volume
unavailability. User-facing delivery is in the single showcase viewer.

## Normative search and spatial scope

DICOM PS3.18 §10.6.1.2.1 defines study search Attribute/Value query pairs
and includes `PatientID`, `StudyDate` and `limit` as examples. DICOM PS3.3
C.7.6.2.1.1 defines patient-space image geometry. An equal
FrameOfReferenceUID is necessary for the current positional links.
Study selection and patient matching do not establish spatial registration.

- [DICOM PS3.18, search](https://dicom.nema.org/medical/dicom/current/output/chtml/part18/sect_10.6.html)
- [DICOM PS3.3, image plane](https://dicom.nema.org/medical/dicom/current/output/chtml/part03/sect_C.7.6.2.html)

## What the specification does not cover

The viewer manages search intent, result projection, reading slots, and
lifetime. F-257 reuses the configured studies and WADO service and the
deployed authentication policy. There is no new backend, service discovery,
patient registry, registration or automatic prior selection.

## Problem and reproducer

Launch the canonical viewer with the synthetic DICOMweb service used by
`tests/browser/dicomweb.mjs`. The DICOMweb panel browses by StudyInstanceUID
but has no study filter, and the single `remoteOwner` in `page.html` means that
a second remote instance replaces the first source cohort even in a multi-cell
layout. Local stacks can already sit side by side.

## Scope, API and compatibility

- Add `#prior-patient-id`, `#prior-study-date`, `#prior-search` and a current
  or prior target choice within the existing DICOMweb panel. Patient ID is
  user-entered, required, trimmed, at most 64 characters and one literal
  value. Reject value separators, wildcard and control characters. Permit an
  optional exact calendar date or a closed ordered date interval and use
  `YYYYMMDD` or `YYYYMMDD-YYYYMMDD` for the query. The browser sends at most
  25 rows per request. Explicit Next page advances the offset by 25 up to
  offset 975. Stop on a short page or at the 1,000-row search limit.
  The existing unfiltered Browse action keeps its behavior. No query value
  enters local storage, viewer logs or error strings.
- Use `DicomwebProvider.searchStudies(options?: QidoSearchOptions)` with the
  existing filters, include fields, limit, offset and abort signal.
  Extend `QidoStudyRow` with optional readonly `studyDate?: string`, projecting
  one valid DA value in `dicomweb.rs` and validating it in
  `dicomweb-viewer.ts`. An absent or empty date displays as unknown. A
  malformed returned optional date refuses the reply by name. The list
  displays the UID and date, without inferring patient identity from a
  service response or the date. Same study cannot fill both current and
  prior roles. Neither label implies a verified relationship or registered
  coordinates.
- The active local viewport can remain current while prior opens remotely.
  Two remote viewports can use independently selected source tuples. Each
  selection opens through the existing series and instance hierarchy and
  existing WADO decode and render workers. One explicit choice can place a
  retrieved image into its intended reading slot. No new pixel path.
- Support independent controls on the two cells. Reuse F-209 option and
  compatible-geometry rules for explicitly enabled links. Where the remote
  facts lack a checked frame of reference and the local reference layer
  excludes remote-owned cells. F-257 exposes the existing named geometry
  refusal for any group containing a remote image. Two compatible local
  cells continue to use F-209. Positional links never substitute an array
  index or common study description for physical alignment.

### Local folder-open timing

The same local folder open supplies the standing release timing. Six
browser upload tasks share the existing file cursor and folder
generation. The native viewer still admits four request bodies and
uses its existing decode workers and retained cache. An admitted body
uses a 32 KiB read buffer, capped at the remaining declared bytes.
The viewer sends the existing header and body of a small successful
file inspection with a vectored write. It preserves the same bounded
send, total deadline, and ordinary response path for other replies.
It keeps the original body ownership and complete reply bytes.

Only the current folder generation publishes a series or a frame.
When an old upload completes after replacement, the viewer forgets
its native file ID. The replacement keeps its accepted pixels and
selection.

## Consumer and provider map

| Consumer and entry point | Concrete provider | Context and observable output |
|--------------------------|-------------------|-------------------------------|
| `#remote` search and result actions | `DicomwebProvider`, `QidoSearchOptions`, `qido_reply`, `qido_project_row` | Frozen search and hierarchy context, projected date and validated UIDs |
| Current and prior viewport display | F-202 `remoteFetchInstance` and `remoteDisplay` route, existing decode/render pair and local viewport store | Committed SOP/frame and transform on each target cell |
| Link/reference controls | F-209 viewer link ownership, existing calibrated geometry in `link.rs` | Existing transforms only for link-eligible groups, or precise refusal |
| Existing single remote/local source controls | Same target lookup and release helpers | Single-cell use retains the normal F-245 behavior |
| Local Folder file intake | Existing native body admission and file inspection through six browser upload tasks | Same file identities and cache ownership, with the original four native body slots |

## State transitions and ownership

| Starting state and input | Commit and output | Failure and recovery |
|--------------------------|-------------------|----------------------|
| Filter submitted or changed | New search revision, immutable request and target, page zero | Abort and discard older query, including its late rejection |
| Search page or hierarchy step resolves | Same query revision and selected hierarchy update the results list | Empty and service-error states are distinct, painted cells remain |
| WADO fetched for a role | A local source or prior remote surface remains present until a matching first frame settles on a staged replacement pair | Stale replies dispose only their own staged pair and retain both painted views |
| A role closes, workspace changes or page exits | Remove target and release its worker pair once, all roles on page exit | Reopen receives fresh source and render identities |
| Viewer changes frame, VOI, viewport or layout while pending | The named target retains its own camera, load token and frame intent | Late reply cannot write other role or resurrect a removed viewport |

The provider continues to own only one staged compressed buffer at a time.
Serialize the fetch/display commit while allowing ordinary browsing and
editing of settled cells. Refactor the remote ownership record into per-cell
ownership indexed by stable viewport identity, with worker spawn and decode
generation checked together. Cap the workspace at two committed remote image
pairs and one separately admitted staging pair. A replacement temporarily owns
the third pair only until first visible settlement or refusal. Refuse a
fourth admission before allocating. The active cell is a UI focus input,
never authority over an in-flight request. Existing stage byte limits,
render limits and release-on-trap policy hold for every pair. Run the loading
and draw hot paths on the same scheduling and rendering providers.

## Numbered acceptance inventory

| ID | Trigger and expected behaviour | Test and wrong implementation rejected | Stage |
|----|--------------------------------|----------------------------------------|-------|
| AC1 | Search from Images for an exact synthetic ID and a date interval, page results, and visually settle two remote studies side by side | `priors.mjs` case `f-257-primary` checks actual query params, first settlement of both canvases, and distinct literal pixels from two Part 10 rows | integrated browser |
| AC2 | Keep independent frames, windows and cameras, and use existing links only where compatible | `f-257-identities` rejects positional linking between remote 2-up or mixed-source cells. Keep the F-209 local shared-frame fixture as a positive control. Independent remote VOI and frame changes still settle in the intended cell | implementation fixture and integrated browser |
| AC3 | Empty, malformed, stale and refused search responses produce their own disposition | `f-257-refusal-retry` holds A while B completes and then releases A. Assert the request does not select a stale target or overwrite B's panel status | integrated browser |
| AC4 | Replace, close and reopen one role while the other stays settled | `f-257-ownership` holds a first-frame reply, observes live pairs and request identities, rejects A after B or after release, checks both painted outputs and successful retry | integrated browser |
| AC5 | Existing browse, single-remote display, local layout and links preserve behavior | `dicomweb.mjs`, `remote-display.mjs`, `link.mjs`, `remote-waveform.mjs` and the full viewer-browser gate | integrated browser |
| AC6 | Each available tier uses the existing remote stack path and named unavailability remains visible | `priors.mjs` paired-draw case on Chromium with the target renderer, plus admitted CPU/refusal cases according to F-202's tier resolution | integrated browser and GPU where applicable |
| AC7 | Document the actual search, single-instance workflow and registration limits | `#prior-search` and two-view case linked from the More row and Use help | integration |
| AC8 | Compare modified remote open and move paths on the same release host | Run the existing F-202/F-245 qualified subjects whose measured boundaries changed, before/after on identical synthetic input. Preserve raw observations and existing threshold policy | implementation and equipped evidence where required |

## Composition with remote MPR

AC9 checks the integrated F-203 owner on an already settled current-study
remote MPR cell. In `priors.mjs` case `f-257-preserves-current-mpr`, open
current, enter MPR and settle a nonconstant plane. Browse, select and
display prior in the other cell. Release prior and keep the current MPR
source, residency, selected plane, visible pixels and tool response
unchanged. Hold a prior response through its release and ensure it
cannot cancel the current volume collector or replace the current plane.
Changes to the current source and an explicit remove-all action still
release that source normally. This composed browser acceptance follows
F-203 remote MPR integration.

## Dependencies, write ownership and verification

Tracked prerequisites F-245, F-202, F-209 and F-021 are complete. Remote MPR composition requires completed F-203. The main
shared file is `examples/folder-viewer/src/page.html`. Also edit
`packages/core/src/dicomweb-viewer.ts`, `examples/folder-viewer/src/dicomweb.rs`,
their focused tests, browser suite and gate registration. Because F-203 edits
the remote provider consumers and other showcase stories edit the page and
gate, serialize those changes and browser/GPU runs. Focused checks are
`bin/ocelli.sh check ocelli-folder-viewer`,
Core typecheck/tests, and the permanent browser suite after the release
worker and viewer builds. The integrated feature profile includes the gate
against the final staged tree. A different package, shader, source or
documented claim needs refreshed evidence.

## Boundary and tier

- wasm-bindgen: existing target only. No new exports are planned.
- Pixels across the boundary: no new crossing. Use the existing worker surface.
- Render-loop allocation: no new allocation. Pair creation occurs at admission.
- unsafe: none.
- Tier A (WebGPU): search and reading, using the existing renderer.
- Tier B (WebGL2): search and reading, using the existing renderer tier policy.
- Tier C (CPU): search and reading on the existing CPU stack route where
  available. Otherwise the actual renderer refusal is shown on that target.

## Tests and parity surface

Use unit cases for QIDO URL projection, date validation and captured scope.
For the affected local path, use the original four standing release
subjects, unchanged fixtures, limits and instrument. Count all 1,693
approved synthetic CT identities before treating a series sentence as
successful intake. Check a real replacement with the sixth upload
pending, native retirement of the late ID and the new folder's
physical pixels. Observe the existing process RSS and resident state
on the same equipped host. Preserve every failed or host-refused
attempt and rerun the comparison on the final combined release.

Keep the existing PS3.3 C.7.6.2.1.1 geometry fixtures unchanged and exercise
`viewer-browser` for selection, ownership and committed pixels. Appendix B lists STACK and
synchronizer-related utility tools. Search and two-study orchestration are
showcase behavior over those providers, without promising a reference
application, registration capability or parity based on a UI label.

## Deviations

No new deviation.

## LLD impact

Update `docs/lld/dicomweb.md`, `docs/lld/viewport.md`,
`docs/lld/feature-availability.md` and `docs/lld/cache.md`. The cache topic
covers the bounded local folder intake in AC8.

## User-facing documentation impact

Update the README, the prior-study More row and the Use workflow with the
verified search and reading controls.

## Open questions

No material operator decision remains for this scope.
