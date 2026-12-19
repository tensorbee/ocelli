# F-333, Separate Slice and Time controls on the folder viewer frame rail for 4D studies

**Status**: approved
**Epic ref**: E38.92
**Sprint**: S55
**Estimate**: 1w

## Normative source, transcribed

HLD section 30, "Out-of-core volume streaming", in `docs/hld/26-differentiating-capabilities.md`, says:

> Time is another chunk axis. This is what makes 4D a first-class data model instead of a special case of the memory problem.

HLD section 10, "What stays TypeScript", in `docs/hld/07-concurrency-and-typescript.md`, lists the work that stays on the main thread, including:

> Tool interaction state machines

HLD section 26, "Performance rules", in `docs/hld/23-performance-rules.md`, says:

> No allocation in the render loop.

> One queue.submit() per frame.

The classic single-frame tags this story evaluates are in PS3.3 C.8.3.1.1, the MR Image Module.

| Tag | Name | VR | VM | Meaning |
|---|---|---|---|---|
| (0020,0100) | Temporal Position Identifier | IS | 1 | Names the temporal position of an image within a group acquired at one spatial position |
| (0020,0105) | Number of Temporal Positions | IS | 1 | Gives the number of temporal positions in that group |

The exact Type and condition wording is to be confirmed against the current edition during implementation. The plan cites the module and the tags, not a remembered Type value.

`docs/lld/series-open.md` records the spatial order this mapping must respect:

> Positioned frames sort by the projection of Image Position Patient onto the first positioned frame's slice normal. That projection is DICOM PS3.3 C.7.6.2.1.1. Equal projections within the existing geometry tolerance stay one slot.

> Inside a slot the order is Stack ID, then In-Stack Position Number, then Temporal Position Index, then instance number, then SOP Instance UID bytes, then frame index, then input index.

The current `ocelli-dicom` reader uses Temporal Position Index (0020,9128), a UL frame-content attribute, in `crates/ocelli-dicom/src/series_open.rs`. It does not read Temporal Position Identifier (0020,0100). This is the cross-story gap F-124 must close for classic single-frame 4D MR. F-333 does not parse tags. It consumes F-124's verified mapping.

## What the specification does not cover

The HLD defines time as a chunk axis for the volume model. It does not define a folder viewer 4D rail, the detection rule, the control presentation, the keyboard policy, the playback wrap or the recommendation format. PS3.3 defines the tags and the spatial ordering, not the UI. F-124's interface shape is decided below. This plan defines the consumer side and the JS adapters.

## Problem and reproducer

Current behavior. A classic single-frame 4D MR study of 8 slices and 12 temporal positions opens as 96 files in one series. `groupSeries` sorts the images by Instance Number, then file name, then frame. The one `#scrub` range walks that flat list. `#counter` says "Image n / 96". There is no Slice control and no Time control.

Reproducer. Generate the study described below. Open it in the folder viewer. Move `#scrub` from image 1 to image 2. Depending on the instance order, the next image may be the next slice at the same time or the next time at the same slice. The counter cannot say which. There is no way to change slice and preserve time, and no way to change time and preserve slice.

Expected observation after this story. The rail shows `Slice 1 / 8` and `Time 1 / 12` for the 4D study. A slice change leaves the time counter at its current value. A time change leaves the slice counter at its current value. Playback advances time within the current slice and wraps at the last time. An ordinary stack still shows one `#scrub` and `Image n / N`.

## Scope, API and compatibility

In scope:

- Consume F-124's Rust-validated dense image index mapping for a series through pure JS forward and inverse adapters.
- Show both Slice and Time controls in the frame rail below the image on every verified local stack with more than one temporal position.
- Preserve the other axis on every change. Derive both axes from the displayed image index, never from a second stored index.
- Use zero-based slice and time indices internally. Display counters are one-based.
- Keep one scrubber and the `Image n / N` counter for every series without a verified 4D mapping.
- Keep the existing playback path, with time advancing within the current slice and wrapping at the last time.
- Name a refused mapping and fall back to one scrubber.
- Record the recommendation in the story evidence.

Non-goals:

- No implementation of F-124's chunked time axis.
- No change to the volume worker, the MPR plane controls or the 3D view.
- No new viewport type.
- No DICOM parsing in TypeScript. The page consumes F-124's mapping.
- No change to ordinary stack ordering when no verified mapping exists.
- No bounce playback. The folder viewer does not read Preferred Playback Sequencing today, and adding it is a separate story.

Public signatures. The page adds consumer-side helpers:

- `axisLayout(series)` returns `{ fourD: true, slices, times }` for a verified mapping, or `{ fourD: false }`.
- `axisForward(series, index)` returns the zero-based `{ slice, time }` for an original image index. It is a pure function over `timeGroups[time][slice]`.
- `axisInverse(series, slice, time)` returns the original image index from `timeGroups[time][slice]`. It is a pure function.
- `nextIndex(vp)` returns the next flat index for playback and the cine line. It is the one provider used by `startPlay`, `upcomingImage` and `syncCineLine`.
- `setAxisSlice(vp, slice)` and `setAxisTime(vp, time)` call `showIndex` with `axisInverse`.
- `syncAxisControls(vp, series)` shows or hides the two controls and writes the one-based counters.

Defaults and refusal policy:

- A series is 4D only when F-124 marks its mapping `verified`, the slice count is greater than one and the time count is greater than one.
- Both controls are required on every verified local stack. Ordinary stacks keep one scrubber.
- A series with a temporal count greater than one but no verified mapping falls back to one scrubber. `#axis-note` names the refusal once.
- A series with one temporal position is an ordinary stack, even if it has many slices.
- Remote frames, MPR cells and waveforms keep their current controls and refusals. The 4D controls are local stack only.

## Consumer and provider map

| Consumer or entry point | Concrete provider | Caller context and policy | Observable output |
|---|---|---|---|
| `groupSeries` | F-124 `/time-groups` result | Local folder open | The verified mapping is attached to the exact `groupSeries` order. No reordering. A stale response is rejected. |
| `#slice-scrub` | `axisInverse(series, slice, currentTime)` | Local stack, 4D series | Displayed image, `#slice-counter` and `#time-counter` |
| `#time-scrub` | `axisInverse(series, currentSlice, time)` | Local stack, 4D series | Displayed image, `#slice-counter` and `#time-counter` |
| `upcomingImage` | `nextIndex(vp)` | Cine playing, 4D series | Next image is the next time at the same slice |
| `startPlay` | `nextIndex(vp)` | Cine playing, 4D series | The awaited step calls `showIndex` with the mapped next index, not `vp.viewIndex + 1` |
| `syncCineLine` | `nextIndex(vp)` | Displayed image, 4D series | The flat next named in the line comes from the same provider |
| `syncScrubber` | `axisLayout(series)` | Local stack, every series | One scrubber or two axis controls |
| `positions` map | `vp.viewIndex` | Tab or source change | The flat index is the input to the test that observes whether the same image is shown |
| Remote frame, MPR cell, waveform | Existing refusal and control paths | Remote, MPR or waveform | One scrubber or the existing plane control, no local 4D controls |

Unchanged consumers: `showIndex`, `togglePlay`, `startPlay`, `stopPlay`, `fileInterval`, `stepInterval`, `syncCineLine`, the video path and the mark and measurement paths. The 4D rail changes which image `showIndex` receives, not how it draws.

## State transitions and invariants

| Entry point and starting state | Input or event | Resulting state and output | Refusal and preserved state |
|---|---|---|---|
| Ordinary stack, one scrubber | Move `#scrub` | `showIndex` changes the image, `#counter` updates | No axis controls are shown |
| 4D series, Slice 3, Time 5 | Move `#slice-scrub` to 6 | Flat index is `axisInverse(6, 5)`, image changes, Time stays 5 | None, the time counter is unchanged |
| 4D series, Slice 3, Time 5 | Move `#time-scrub` to 7 | Flat index is `axisInverse(3, 7)`, image changes, Slice stays 3 | None, the slice counter is unchanged |
| 4D series playing | Next cine step | `nextIndex(vp)` returns `axisInverse(currentSlice, (currentTime + 1) % times)`, so Time advances and Slice stays | At the last time the next is Time 1 of the same Slice |
| 4D series playing, awaited step | User jumps to another image | The stale step must not advance from the old index. After the await the loop checks the play token and the current index. | A late refusal must not overwrite the user's newer position. The test must observe the remaining state. |
| 4D series playing | Slice change | Playback continues at the new slice and the same time | The play token and the timer are unchanged |
| 4D series, tab change | Switch Image to Compare | `syncScrubber` re-derives the counters from `vp.viewIndex` | The test must observe that the displayed image and both axes are unchanged. The design does not assume it. |
| Series declares temporal positions, mapping refused | Open the series | One scrubber, `#axis-note` names the refusal | No guessed mapping. The test must observe the flat index after the refusal. |
| Remote frame or MPR cell | Open the cell | Existing remote or plane controls | The local 4D controls are hidden |

Invariants:

- `vp.viewIndex` is the only displayed-image state. `(slice, time)` is derived from it on every sync. There is no second axis state to drift.
- For a verified mapping, `axisForward(axisInverse(slice, time))` returns the same zero-based pair for every valid pair.
- A slice change never changes the time counter. A time change never changes the slice counter.
- A series without a verified mapping never shows two controls.
- `nextIndex(vp)` is the one provider for `startPlay`, `upcomingImage` and `syncCineLine`. No caller computes `vp.viewIndex + 1` for a 4D series.
- The `positions` map is the input to the test that observes whether a ribbon tab change or a source refresh preserves the same image. The design does not assume it.

## Ownership, commit and recovery

| Resource or visible state | Acquired or staged by | Lifetime identity | Observable commit point | Failure and duplicate behavior |
|---|---|---|---|---|
| `series.axis` | F-124 reply, attached by `groupSeries` | Series key | The series is grouped and the rail is synced | A missing or unverified axis leaves the one-scrubber path |
| `vp.viewIndex` | `showIndex` | Viewport and load token | The frame is published and painted | The test must establish the state after a refused or superseded load. No preservation is assumed. |
| `#slice-counter` and `#time-counter` | `syncAxisControls` | Displayed image | Counter text after the image is published | A stale sync cannot write counters for another series |
| `positions` map | `showIndex` | Series key | Per-series position write | The test must establish that reopening the same series restores the same flat index. |

No external resource is acquired. The rail is DOM. The only commit point is the existing `showIndex` publication. A duplicate axis request with the same value is a no-op. A refused mapping must not replace the last usable rail.

## Numbered acceptance inventory

| ID | Trigger and expected behavior | Test or observation | Wrong implementation rejected | Evidence stage and owner |
|---|---|---|---|---|
| AC1 | The generated 4D study shows separate Slice and Time controls with `Slice n / 8` and `Time t / 12`. The synthetic CT shows one `#scrub` and `Image n / N`. | Browser case on the release viewer with the generated study and the synthetic CT | Two controls for every stack, one scrubber for the 4D study, or counters that read the flat index | Integrated, viewer owner |
| AC2 | A Slice change preserves Time. A Time change preserves Slice. The displayed image matches F-124's mapping for the selected pair. | Unit cases on `axisInverse` and `axisForward` plus browser marker check | Recomputing the index from Instance Number, resetting the other axis, or transposing slice and time | Implementation and integrated, page owner |
| AC3 | `startPlay`, `upcomingImage` and `syncCineLine` use one `nextIndex(vp)` provider. Playback advances Time within the current Slice, wraps from the last Time to Time 1, and preserves Slice. A user jump during an awaited step does not let the stale step advance from the old index. | Unit case on `nextIndex` plus browser playback and user-jump case | Keeping `showIndex(vp, vp.viewIndex + 1)` in `startPlay`, using a separate flat next in `syncCineLine`, or advancing after a stale await | Implementation and integrated, page owner |
| AC4 | With focus on `#slice-scrub` or `#time-scrub`, Arrow, Home and End change that axis only. Global ArrowUp and ArrowDown and Space keep their existing behavior outside the controls. | Browser keyboard case | A global key handler that also fires while an axis control is focused, or a new shortcut that steals ArrowUp or Space | Integrated, viewer owner |
| AC5 | A series that declares temporal positions but has no verified mapping falls back to one scrubber and names the refusal. A tab or source change must be observed to preserve the current image. | Unit refusal case and browser tab and source case | A guessed mapping, a silent one-scrubber fallback, or a position reset on a tab change | Implementation and integrated, page owner |
| AC6 | The independent marker at the expected `(slice, time)` cell is shown, and the marker from the previous timepoint is not, for one slice change and one time change. | Browser probe readout or canvas check at the expected marker pixel | A page that updates counters without changing the image, or an off-by-one timepoint | Integrated, viewer owner |
| AC7 | The equipped browser run uses the approved Chrome 159.0.8154.112 on the Quadro P400 Linux host and exercises the generated 4D study, an ordinary stack and the existing scrubber. | `bin/ocelli.sh gate viewer-browser` with `OCELLI_F262_EQUIPPED=1` and `OCELLI_F262_CHROME_VERSION=159.0.8154.112` | Native-only proof, a portable-only run, or a mock 4D series | External, equipped host owner |
| AC8 | The story evidence records the recommendation and the observed behavior, including the ordinary-stack single scrubber result. | F-333 progress note and the AS_BUILT entry | An implementation with no recorded recommendation, or a recommendation that ignores the ordinary-stack result | Completion, story owner |
| AC9 | A shuffled nonadjacent mapping wraps Time correctly. Consecutive times are not adjacent image indices. A late refusal after a user jump leaves the newer position and counters intact. | Unit case on a shuffled mapping plus browser late-refusal case | A `+1` flat next, an off-by-one wrap, or a late refusal that overwrites the newer position | Implementation and integrated, page owner |
| AC10 | The permanent generated test fixture is the committed generator run at test time. The external preflight fixture is the already-generated study outside git. Each observation names which fixture it used. | Browser case and equipped preflight receipt | Treating the external fixture as the permanent test, or recording no fixture identity | Integrated and external, viewer owner |

## Approach

The smallest implementation is in `examples/folder-viewer/src/page.html` and its tests.

1. `groupSeries` keeps its final `series.images` order. It does not reorder a verified 4D series by the mapping. The page attaches the verified `/time-groups` result to that exact order. A response for another order or series is stale and is rejected. `timeGroups[time][slice]` maps to the original image index. The inverse gives `slice` and `time` for that index.
2. Add `#slice-scrub`, `#slice-counter`, `#time-scrub`, `#time-counter` and `#axis-note` to the `.scrubber` row. Hide them by default. Keep `#scrub` and `#counter` for the ordinary path. Use two labelled range inputs with counters, matching the existing scrubber.
3. Add `axisLayout`, `axisForward`, `axisInverse`, `nextIndex`, `setAxisSlice`, `setAxisTime` and `syncAxisControls`. `axisForward` and `axisInverse` are pure JS adapters over the Rust-validated dense mapping. Internal indices are zero-based. Counters add one. Derive both axes from `vp.viewIndex`. Do not add a second index state.
4. In `syncScrubber`, branch on `axisLayout(series)`. For a 4D series, hide `#scrub` and `#counter`, show the two controls, and write the two counters. For an ordinary series, show `#scrub` and `#counter`, hide the two controls and `#axis-note`.
5. Add `nextIndex(vp)` and use it in `upcomingImage`, `startPlay` and `syncCineLine`. For a 4D series it returns `axisInverse(currentSlice, (currentTime + 1) % times)`. For an ordinary series it returns the current flat next. `startPlay` must call `showIndex(vp, nextIndex(vp))`, not `showIndex(vp, vp.viewIndex + 1)`. `syncCineLine` must name the same flat next. In the `startPlay` loop, capture the expected index before the await. After the await, check `playing`, `token === playToken` and `vp.viewIndex === expected`. A stale step does not advance from the old index. A late refusal leaves the newer position to the test observation.
6. Add local `keydown` handlers to the two axis inputs that stop propagation, so the global ArrowUp and ArrowDown handlers do not also step the flat index. The range input's native Arrow, Home and End handling changes the value and fires `input`.
7. In the input handlers, call `setAxisSlice` or `setAxisTime`. The handler computes the flat index from the current other axis and calls `showIndex`. The test must observe what remains after a refusal. The design does not assume the old image or counters remain.
8. For a refused mapping, show `#axis-note` with one sentence and keep the one-scrubber path. Do not guess a mapping.
9. Add `page-4d.test.ts` with the actual page functions. Build the image list from the generated study's known attributes, not from the page's own output. Test the round-trip for all 96 pairs, the two axis changes, the shared `nextIndex` provider, a shuffled nonadjacent mapping, the late refusal and the stale user jump.
10. Add `four-d.mjs` as the browser case. Run the committed generator into a fresh temporary directory, open it with `#folder`, and check the counters, the probe marker, the keyboard, the playback, the shuffled wrap and the late refusal. Then open the synthetic CT and check the single scrubber. Record the case receipt and name the permanent generated test fixture. The external preflight fixture is separate and is named in the equipped receipt.

Rejected alternatives:

- Parsing (0020,0100) and (0020,0105) in TypeScript. It duplicates DICOM parsing outside the core and violates the boundary.
- Deriving the axes from Instance Number. The DICOM skill says never sort by Instance Number, and real studies vary.
- Adding a second `(slice, time)` state beside `vp.viewIndex`. It creates two sources of truth that can drift.
- Showing two controls for every series. The story asks to confirm ordinary stacks keep one scrubber.
- Adding bounce playback. It needs Preferred Playback Sequencing, which the folder viewer does not read today.

## The synthetic 4D study

The study is already generated outside git. There are two distinct fixtures.

The permanent generated test fixture is the committed generator source. The browser case runs it into a fresh `mkdtemp` directory and removes it after the run. The generator is tracked. The DICOM output is not.

The external preflight fixture is the already-generated study outside git. Its SHA-256 manifest is recorded in the equipped receipt. It is not the permanent test fixture.

| Attribute | Value |
|---|---|
| SOP Class UID | `1.2.840.10008.5.1.4.1.1.4`, MR Image Storage |
| Modality | `MR` |
| Number of Frames | absent or `1`, classic single-frame |
| Rows and Columns | `192` and `192` |
| Pixel Spacing | `1\1`, square |
| Image Orientation Patient | `1\0\0\0\1\0` |
| Image Position Patient | `0\0\{3 * z}`, 3 mm z spacing |
| Slice Thickness | `3` |
| Spacing Between Slices | `3` |
| Temporal Position Identifier | `1` to `12`, one-based DICOM value |
| Number of Temporal Positions | `12` |
| Series Instance UID | one UID for all 96 files |
| Frame of Reference UID | one UID |
| Instance Number | `1` to `96`, assigned in a known order but never used as the axis source |
| Photometric Interpretation | `MONOCHROME2` |
| Bits Allocated, Bits Stored, High Bit | `16`, `12`, `11` |
| Pixel Representation | `0`, unsigned |
| Transfer Syntax | Explicit VR Little Endian, `1.2.840.10008.1.2.1` |
| Patient Name and Patient ID | empty, no patient data |

Independent visual markers. Zero-based `z` and `t` name the slice and time. The slice bar is at `x=10`, `y=12+21*z`, with value `3000`. The moving disc is at `x=30+12*t`, `y=96`, with value `4095`. The bar position identifies the slice. The disc position identifies the time. The values are fixed sentinels. A wrong timepoint changes the disc position. A transposed slice and time changes both positions. The browser case reads the stored values with the probe readout, not the displayed grey, so window and level cannot mask a wrong timepoint. The marker is derived by hand from this table and the generator, not from the page's output.

## Dependencies, write ownership and resources

Declared dependencies: F-124 for the 4D model and F-331 for the ribbon. F-331 is complete. F-124 is pending and is 12 engineer-weeks.

Source-level dependencies:

- F-124 supplies the Rust-validated dense image index mapping. The page gets pure JS forward and inverse adapters over it. F-333 does not parse tags.
- `examples/folder-viewer/src/page.html` is shared with F-332 and other viewer stories. Only one writer may hold it at a time. F-332 lands first because it changes the Playback ribbon and the scrubber row.
- `examples/folder-viewer/src/page-video.test.ts` is shared with F-332. Serialize the stories or use a three-way merge.
- `examples/folder-viewer/tests/browser/workflow-recipes.json` and the case receipts may be shared with other viewer stories. Coordinate names and receipts.
- The generated study is outside git. It must not be added to the corpus or to any tracked path.
- Serial order for S55 is F-332, then F-123, then F-124, then F-333.
- No automatic carry. Only the operator can explicitly park a story, with a named reason. A guessed mapping is not acceptable.

## Verification and evidence reuse

Focused checks:

- `npm run lint`
- `npm run typecheck`
- `npm test -- page-4d`
- `npm test -- page-video`

Feature verification:

- `bin/ocelli.sh gate viewer-browser` with `OCELLI_F262_EQUIPPED=1` and `OCELLI_F262_CHROME_VERSION=159.0.8154.112` on the Linux host with the NVIDIA Quadro P400.
- `bin/ocelli.sh gate --floor`.
- The feature profile for the story, not `gate --sprint`. The sprint profile runs once after every S55 story is complete, per `.claude/WORKFLOW.md`.

Evidence identities:

- The source tree hash and the viewer binary SHA-256 from the case receipt.
- The approved Chrome version `159.0.8154.112`.
- The host class, Linux with the Quadro P400.
- The permanent generated test fixture's generator source hash and run-time output hash.
- The external preflight fixture's SHA-256 manifest.
- The named browser case and its receipt.
- The F-124 mapping tree hash that the page consumed.

Invalidation:

- Any tree change, including a plan, LLD or user-guide edit, invalidates the receipt.
- A different Chrome version, viewer binary or generated study invalidates the receipt.
- A portable run does not satisfy the equipped row.
- A mock or hard-coded mapping does not satisfy AC2 or AC6.

Performance: no performance claim. The rail adds DOM nodes and no render-loop allocation. The benchmark harness is not required. If a playback cost claim is added later, it needs the harness, a release build and a stated threshold.

## Boundary and tier

- wasm-bindgen: not touched
- Pixels across the boundary: no
- Render-loop allocation: none. The rail is DOM. The existing viewport buffers are unchanged.
- unsafe: none
- Tier A (WebGPU): full, the same controls and the same displayed pixels as today
- Tier B (WebGL2): full, the same controls and the same displayed pixels as today
- Tier C (CPU): full, the same controls and the same displayed pixels as today. A tier that cannot draw reports unavailable as today, it does not produce a different result.

## Tests

| Category | What it proves | Where |
|---|---|---|
| unit | Axis layout, forward and inverse adapters, counter text, shared `nextIndex`, shuffled mapping, late refusal and stale user jump | New `examples/folder-viewer/src/page-4d.test.ts` with the actual page functions |
| property | `axisForward(axisInverse(slice, time))` returns the same zero-based pair for all 96 pairs | New `page-4d.test.ts` |
| browser | The permanent generated test fixture, the marker, the counters, keyboard, playback, shuffled wrap, late refusal, the ordinary stack and tab and source preservation | New `examples/folder-viewer/tests/browser/four-d.mjs` with case receipts |
| browser, external | The external preflight fixture is named separately and its SHA-256 manifest is recorded in the equipped receipt | The equipped preflight procedure |
| fixture | Not applicable for product pixel or geometry arithmetic. The marker expectation is hand-derived from the generated study and PS3.3 tags, not from the implementation. | The browser case states the derivation |
| golden | Not applicable, no rendered frame comparison against cornerstone3D | Not applicable |
| conformance | Not applicable, no transfer syntax change | Not applicable |

## Parity surface covered

None directly. Appendix B names STACK under Viewport types. This story exercises STACK with a 4D series and adds no viewport type. The observation it can establish is that stack navigation remains available under the existing capability rules. The HLD defines no 4D viewport type. No new parity observation is claimed and none is unavailable.

## Deviations

None. No new deviation. D-04, D-07 and D-38 are existing context and are not changed. The classic single-frame temporal tags are not a deviation. They are the standard's tags for this acquisition.

## LLD impact

`docs/lld/feature-availability.md` for the frame rail and the 4D capability. `docs/lld/series-open.md` for the temporal axis, the mapping and the classic single-frame tags.

## User-facing documentation impact

`README.md`, `examples/folder-viewer/src/use.html` and `examples/folder-viewer/src/more.html`. Describe the separate Slice and Time controls for a 4D study, the preserved other axis, the counters and the one scrubber for an ordinary stack.

## Decisions

1. F-124 supplies a Rust-validated dense image index mapping. The JS page gets pure forward and inverse adapters. Internal slice and time indices are zero-based. Display counters are one-based.
2. Both Slice and Time controls are required on every verified local stack with more than one temporal position. Ordinary stacks keep one scrubber.
3. Playback loops Time and keeps Slice. `nextIndex(vp)` is the single provider for `startPlay`, `upcomingImage` and `syncCineLine`. `startPlay` must not compute `vp.viewIndex + 1` independently. After an awaited step, the loop checks the play token and the current index. A stale step does not advance from the old index.
4. A late refusal does not overwrite the user's newer position. The test must observe the remaining state. The design does not assume `showIndex` preserves it.
5. An invalid or unverified mapping falls back to one scrubber with one named refusal in `#axis-note`. No guessed mapping.
6. The permanent generated test fixture is the committed generator run at test time. The external preflight fixture is the already-generated study outside git. The evidence names which fixture each observation used.
7. Two range inputs with one-based counters and native keyboard handling. The 4D controls are hidden for remote frames, MPR cells and waveforms. These are routine choices.
8. Serial order is F-332, then F-123, then F-124, then F-333. There is no automatic carry. Only the operator can explicitly park a story, with a named reason.

## Open questions

None material. Codex settled the decisions above by delegated design approval.
