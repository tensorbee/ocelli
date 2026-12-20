# F-332, File timing and Custom FPS in the folder viewer Playback ribbon

**Status**: approved
**Epic ref**: E38.91
**Sprint**: S55
**Estimate**: 1w

## Normative source, transcribed

HLD section 10, "What stays TypeScript", in `docs/hld/07-concurrency-and-typescript.md`, keeps DOM and pointer work on the main thread:

> Cornerstone has 531 addEventListener sites, 137 uses of document, and 72 createElement calls, and pointer handling is the one workload where crossing into WebAssembly makes things measurably worse.

The same section lists the work that stays in TypeScript, including:

> Tool interaction state machines

> Framework bindings, DICOMweb fetch and authentication

HLD section 26, "Performance rules", in `docs/hld/23-performance-rules.md`, says:

> No allocation in the render loop.

> One queue.submit() per frame.

`docs/lld/series-open.md` records the timing rule this story must preserve:

> PS3.3 C.7.6.5.1.1 defines Frame Time as the interval between frames of one multi-frame image, so on an object of one frame a Frame Time of zero is `Unavailable` and not an error.

> The folder viewer's inspect reply reports it as `cine` and `frameTimeMs`, and its Play waits that Frame Time only between frames of the same file.

The current page implements that rule in `fileInterval`, which returns null when the step leaves the file, and in `stepInterval`, which falls back to `1000 / fps`. The current control for that fallback is the hidden `#use-slider` button in the scrubber row.

## What the specification does not cover

The HLD does not specify the Playback ribbon layout, the timing mode control, its persistence or the exact sentences. F-331 approved the ribbon and placed Play and FPS there. The DICOM timing sources are specified, but the UI policy that chooses between file timing and a custom rate is not. This plan makes those choices and records them under Decisions where they are material.

## Problem and reproducer

Current behavior. Open a study whose images carry Frame Time. `#use-slider` appears in the `.scrubber` row below the image, while `#fps` sits in the Playback ribbon and is disabled. A user who wants a custom rate must find a control below the image, and the ribbon does not say which timing source is active.

Open a study with no usable Frame Time. `#use-slider` is hidden, `#fps` is enabled, and `#cine-line` says "The rate is the slider."

Reproducer. Open the synthetic CT from `examples/folder-viewer/src/synthetic.rs`. The `#fps` slider is enabled and `#use-slider` is hidden. Open a folder whose images carry Frame Time 40 ms. The `#use-slider` button appears below the image and `#fps` is disabled. The expected observation after this story is two named modes beside `#fps`, with File timing active and Custom FPS available in both cases.

## Scope, API and compatibility

In scope:

- Replace `#use-slider` with a two-mode control in `#ribbon-panel-playback`, beside `#fps`. The modes are File timing and Custom FPS.
- Keep `#cine-line`, `#scrub` and `#counter` in the `.scrubber` row below the image.
- Preserve same-file Frame Time and same-stream video interval. Preserve the custom-rate fallback for every step that has no file interval.
- Preserve the `cineFps` preference, its legacy `ocelli.fps` key, its 1 to 30 validation and its 10 fallback with the existing sentence.
- Preserve Space as the cine shortcut and the existing pointer and keyboard scrubbing paths.

Non-goals:

- No change to the cine timer, the frame pacing algorithm or the `playLate` report.
- No new timing source. Frame Time Vector, Recommended Display Frame Rate and Cine Rate remain non-playable sources that fall back to Custom FPS.
- No new global shortcut.
- No persistence of the selected mode.
- No change to video decode or native video capability.

Public signatures. The page keeps its current function names where possible and adds one state variable:

- `let timingMode = "file"` or `"custom"`.
- `fileInterval(from, to)` returns null when `timingMode === "custom"`. Otherwise it keeps its current same-file and video rules.
- `stepInterval(from, to)` keeps its current order. File interval first, then `1000 / (Number(fpsInput.value) || 10)`.
- `timingState(image, next)` returns `{ offered, text }`. `syncTimingControls(state)` sets the two buttons and `#fps.disabled` from that one state. `syncCineLine()` writes the sentence and keeps the `cineShown` cache. The split is a routine choice so the cache and the controls read the same object.

Defaults and refusal policy:

- The preferred mode is File until the user explicitly selects Custom FPS. The preferred mode is session-only. On reload it returns to File.
- File timing is visible and disabled when not offered. The existing sentence names why the rate is the slider.
- When File is preferred and a step has no valid file interval, the step uses the saved Custom FPS rate as an effective fallback. The fallback does not change the preferred mode and does not write `cineFps`.
- Custom FPS is always enabled. Selecting it explicitly enables `#fps` and persists `cineFps` as today.
- An invalid saved `cineFps` falls back to 10 and writes the existing refusal sentence.

## Consumer and provider map

| Consumer or entry point | Concrete provider | Caller context and policy | Observable output |
|---|---|---|---|
| `#timing-file` and `#timing-custom` buttons | page `timingMode` | Local stack or video, not a waveform or remote frame | `aria-pressed` on exactly one button, `#fps` enabled only in Custom FPS |
| `#fps` range input | `cineFps` preference | Custom FPS mode | `#fps-value` text, `1000 / fps` interval |
| `#timing-file` selection | `fileInterval` | Same-file Frame Time or same-stream video interval | Frame Time or stream interval in `#cine-line`, `#fps` disabled |
| `startPlay` | `stepInterval` | Local stack or video | Timer wait per step, `playLate` unchanged |
| `#scrub` range input | `showIndex` | Image and Compare tabs | Displayed image and `#counter` |
| Preferences load and save | `ocelli.prefs` and legacy `ocelli.fps` | Page reload | Restored `cineFps`, mode resets to File timing when offered |

Unchanged consumers: `togglePlay`, `stopPlay`, `syncCineLine` callers, the waveform refusal, the remote-frame refusal, the MPR scrubber branch and the video failure path. Their behavior is preserved.

## State transitions and invariants

| Entry point and starting state | Input or event | Resulting state and output | Refusal and preserved state |
|---|---|---|---|
| File timing offered, File timing active | Click Custom FPS | `timingMode = "custom"`, `#fps` enabled, interval `1000 / fps`, sentence names the slider | None, the displayed image and `playToken` are unchanged |
| Custom FPS active | Click File timing, file timing offered | `timingMode = "file"`, `#fps` disabled, interval is Frame Time or video interval | None, the displayed image is unchanged |
| File timing not offered, Custom FPS active | Click File timing | Refused, mode stays Custom FPS, sentence names the file's timing source | `timingMode` unchanged, `#fps` remains enabled |
| Cine playing in File timing | Step leaves the file | `fileInterval` returns null, `stepInterval` uses the saved `1000 / fps` for that step, the preferred mode stays File and `cineFps` is not written | The file interval is not applied across files |
| Cine playing in Custom FPS | Step within one file | `fileInterval` returns null because the mode is custom, `stepInterval` uses the custom rate | File timing is not silently applied |
| Saved `cineFps` invalid | Page load | `cineFps = 10`, existing refusal sentence | The mode remains File timing when offered |
| Waveform or remote frame | Click Play or a timing button | Existing refusal sentence, no local play | Mode and displayed image unchanged |

Invariants:

- `#scrub` and `#counter` remain in the `.scrubber` row for every ribbon tab.
- `timingMode` is the only new state. It never changes `vp.viewIndex`, `playToken` or the active tool.
- A cross-file step never uses Frame Time. A cross-stream step never uses a video interval. This is PS3.3 C.7.6.5.1.1.
- The effective fallback never writes `cineFps` and never changes the preferred mode. A cross-file or cross-viewport step uses the saved rate for that step only.
- The sentence and the disabled state agree. A disabled File timing button always has a sentence that names the reason.

## Ownership, commit and recovery

| Resource or visible state | Acquired or staged by | Lifetime identity | Observable commit point | Failure and duplicate behavior |
|---|---|---|---|---|
| `timingMode` | Page on open and button clicks | Page session | Button `aria-pressed` and `#fps` disabled state | Repeated click on the active mode is a no-op |
| `cineFps` preference | `savePreference` on `#fps` change | `ocelli.prefs` and legacy `ocelli.fps` | Preference write | Existing `prefs.writeFailures` path and sentence, the in-memory value still applies |
| `#fps` disabled state | `syncTimingControls` | Displayed image | Re-render of the control state | A held or stale sync cannot enable `#fps` while File timing is active |

No external resource is acquired. The preference write is the only side effect, and it uses the existing failure path. A duplicate request with the same mode leaves the same state.

## Numbered acceptance inventory

| ID | Trigger and expected behavior | Test or observation | Wrong implementation rejected | Evidence stage and owner |
|---|---|---|---|---|
| AC1 | The Playback ribbon shows File timing and Custom FPS beside FPS. Exactly one is active. File timing is active by default when the displayed image offers a same-file Frame Time or a same-stream video interval. | Browser case on the release viewer | Leaving `#use-slider` in the scrubber, duplicating FPS, or showing two active modes | Integrated, viewer owner |
| AC2 | With File timing active, `#fps` is disabled and a same-file step waits Frame Time. A cross-file step uses the saved Custom FPS. | Unit case on `fileInterval` and `stepInterval` plus browser playback | Applying Frame Time across files or ignoring the custom fallback | Implementation and integrated, page owner |
| AC3 | Selecting Custom FPS explicitly enables `#fps` and persists `cineFps`. When File is preferred, a cross-file, cross-viewport or invalid-timing step uses the saved rate for that step without changing the mode or writing the preference. A vector, rate-only, unusable, unreadable or no-Frame-Time file keeps the existing sentence. | Unit cases for every `cine` value, cross-file and cross-viewport fallback, plus browser reload | Writing `cineFps` on an effective fallback, inventing a rate, hiding the reason, or leaving `#fps` disabled with no mode | Implementation and integrated, page owner |
| AC4 | Video with a same-stream interval uses File timing. A cross-stream step or an unavailable stream interval uses Custom FPS. | Unit cases on `videoInterval` and browser video case | Applying one stream's interval to another stream | Implementation and integrated, page owner |
| AC5 | `#scrub` and `#counter` stay visible below the image in Image and Compare. Pointer input and Arrow, Home and End on `#scrub` change the image. | Browser case that switches tabs and scrubs by pointer and keyboard | Moving the scrubber into the ribbon or losing it on a tab change | Integrated, viewer owner |
| AC6 | Space toggles cine from Image and Compare. A focused range input keeps its own keys. Text and number inputs keep the existing typing-target rule. | Browser keyboard case | A global Space handler that fires while a control is focused, or a new shortcut that steals Space | Integrated, viewer owner |
| AC7 | Reload restores `cineFps` and the preferred mode returns to File. File timing is active again when offered. An invalid saved rate falls back to 10 with the existing sentence. | Browser reload case | Persisting a stale mode that hides valid file timing | Integrated, viewer owner |
| AC8 | The equipped browser run uses the approved Chrome 159.0.8154.108 on the equipped Mac and exercises the actual ribbon controls, the scrubber and the counter. | `bin/ocelli.sh gate viewer-browser` with `OCELLI_F262_EQUIPPED=1` and `OCELLI_F262_CHROME_VERSION=159.0.8154.108` | Unit-only proof or a run outside the approved equipped profile | External, equipped host owner |
| AC9 | Switch File timing to Custom FPS while cine is playing and from the Compare tab. The next step uses the new mode, the play token continues and the displayed image does not jump. | Browser case that switches mode during playback and from Compare | A stale asynchronous step that uses the old mode or restarts playback | Integrated, viewer owner |

## Approach

The smallest implementation is in `examples/folder-viewer/src/page.html`.

1. In `#ribbon-panel-playback`, replace the bare FPS label with a `ribbon-fps` group that holds `#fps`, `#fps-value`, `#timing-file` and `#timing-custom`. Use two buttons with `aria-pressed` and visible labels. This matches the existing ribbon button pattern and avoids a new form control.
2. Remove `#use-slider` from the `.scrubber` markup and its CSS. Keep `#cine-line`, `#scrub` and `#counter`.
3. Replace `let useSlider = false` with `let timingMode = "file"`. Update `fileInterval` to return null when `timingMode === "custom"`. Leave `stepInterval` unchanged.
4. Replace the control half of `syncCineLine` with `timingState(image, next)` and `syncTimingControls(state)`. The state carries `offered` and the existing sentence, so the disabled button and the reason never disagree. `syncTimingControls` sets the two buttons and `#fps.disabled`. Keep the `cineShown` cache so the DOM is not written on every frame.
5. Replace the `#use-slider` click handler with handlers for the two buttons. A click on File timing when it is not offered is refused and leaves the mode and sentence unchanged. A click on either button on a waveform or remote frame writes the existing refusal sentence and leaves the mode unchanged.
6. Keep the `#fps` input and change handlers. The `input` handler still updates `#fps-value`. The `change` handler still saves `cineFps`. The `sculpt` guard stays.
7. Update the page functions and tests that read `useSlider`. `page-video.test.ts` passes `useSlider` in its harness globals. Replace it with `timingMode`. Add cases for the two modes, the cross-file fallback and the video interval.
8. Update the browser cases that click `#play`, press Space or read `#fps`. Add a case that opens a Frame Time study, switches to Custom FPS, reloads and confirms the saved rate. Add a case that opens the synthetic CT and confirms File timing is disabled with a sentence. Add a case that switches the mode while cine is playing and from the Compare tab. The next step uses the new mode and the displayed image does not jump.

Rejected alternatives:

- A radio group. It adds a second form pattern beside the existing ribbon buttons.
- Persisting the mode. It can hide valid file timing after a reload and is not asked for by the story.
- Keeping `#use-slider` and adding a second control. It duplicates the mode and leaves two owners.
- A new global shortcut for the mode. Space is already the cine shortcut and the story asks to preserve it.

## Dependencies, write ownership and resources

Declared dependencies: F-331 for the ribbon and F-262 for the viewer gate. Both are complete.

Source-level dependencies:

- `examples/folder-viewer/src/page.html` is shared with F-331, F-332, F-333 and other viewer stories. Only one writer may hold it at a time.
- `examples/folder-viewer/src/page-video.test.ts` is shared with F-333. Serialize the two stories or use separate worktrees with a three-way merge.
- `examples/folder-viewer/tests/browser/preferences.mjs`, `view-tools.mjs` and `workflow-recipes.json` may be shared with other viewer stories. Coordinate the case names and receipts.
- Serial order for S55 is F-332, then F-123, then F-124, then F-333. F-332 lands first.
- No automatic carry. Only the operator can explicitly park a story, with a named reason.

No GPU, corpus or browser exclusivity is needed for the unit work. The equipped browser run takes the viewer and the adapter, so it runs serially with other equipped runs, per the sprint note on adapter contention.

## Verification and evidence reuse

Focused checks:

- `npm run lint`
- `npm run typecheck`
- `npm test -- page-video`
- The new unit file for the timing modes, if one is added.

Feature verification:

- `bin/ocelli.sh gate viewer-browser` with `OCELLI_F262_EQUIPPED=1` and `OCELLI_F262_CHROME_VERSION=159.0.8154.108` on the equipped Mac.
- `bin/ocelli.sh gate --floor`.
- The feature profile for the story, not `gate --sprint`. The sprint profile runs once after every S55 story is complete, per `.claude/WORKFLOW.md`.

Evidence identities:

- The source tree hash and the viewer binary SHA-256 from the case receipt.
- The approved Chrome version `159.0.8154.108`.
- The host class, macOS with the equipped Apple GPU and VideoToolbox.
- The synthetic CT fixture and the synthetic video fixture. No corpus bytes.
- The named browser case and its receipt.

Invalidation:

- Any tree change, including a plan, LLD or user-guide edit, invalidates the receipt.
- A different Chrome version or viewer binary invalidates the receipt.
- A portable run does not satisfy the equipped row.

Performance: no performance claim. The control adds DOM nodes and no render-loop allocation. The benchmark harness is not required. If a timing claim is added later, it needs the harness, a release build and a stated threshold.

## Boundary and tier

- wasm-bindgen: not touched
- Pixels across the boundary: no
- Render-loop allocation: none. The controls are DOM. The existing viewport buffers are unchanged.
- unsafe: none
- Tier A (WebGPU): full, the same controls and the same displayed pixels as today
- Tier B (WebGL2): full, the same controls and the same displayed pixels as today
- Tier C (CPU): full, the same controls and the same displayed pixels as today. A tier that cannot draw reports unavailable as today, it does not produce a different result.

## Tests

| Category | What it proves | Where |
|---|---|---|
| unit | Mode selection, same-file interval, cross-file fallback, video interval, sentences and preference validation | `examples/folder-viewer/src/page-video.test.ts` and a new `page-playback.test.ts` if the cases outgrow the file |
| browser | The actual ribbon controls, scrubber and counter, pointer and keyboard scrubbing, Space, reload, and the timing mode switch during playback and in Compare | `examples/folder-viewer/tests/browser/preferences.mjs` extended and a new `playback-timing.mjs` with case receipts |
| property | Not applicable, no arithmetic | Not applicable |
| fixture | Not applicable, no pixel or geometry arithmetic | Not applicable |
| golden | Not applicable, no rendered frame comparison | Not applicable |
| conformance | Not applicable, no transfer syntax change | Not applicable |

## Parity surface covered

None directly. Appendix B names STACK and VIDEO under Viewport types. This story exercises both and changes neither. The observations it can establish are that stack and video playback remain available under the existing capability rules. No new parity observation is claimed and none is unavailable.

## Deviations

None. No new deviation. D-04, D-07 and D-38 are existing context and are not changed.

## LLD impact

`docs/lld/feature-availability.md` for the Playback controls and the timing fallback. `docs/lld/series-open.md` for the folder viewer's use of Frame Time and the custom fallback.

## User-facing documentation impact

`README.md`, `examples/folder-viewer/src/use.html` and `examples/folder-viewer/src/more.html`. Replace the "Use the slider" description with File timing and Custom FPS, name the same-file rule and the custom fallback, and keep the scrubber and counter description.

## Decisions

1. File timing is visible and disabled when unavailable. The existing sentence names the reason. It is not hidden.
2. The preferred mode is File until the user explicitly selects Custom FPS. The mode is session-only. On reload it returns to File.
3. An explicit Custom FPS selection persists `cineFps` as today. A cross-file, cross-viewport or invalid-timing effective fallback uses the saved rate without changing the mode or writing `cineFps`.
4. The saved FPS preference is kept. No new preference key is added.
5. The browser case switches the timing mode while cine is playing and from the Compare tab. The next step uses the new mode and the displayed image does not jump.
6. Two buttons with `aria-pressed` beside `#fps`. `#cine-line` stays in the scrubber. These are routine choices.
7. Serial order is F-332, then F-123, then F-124, then F-333. There is no automatic carry. Only the operator can explicitly park a story, with a named reason.

8. The operator approved this Mac and Chrome 159.0.8154.108 for S55.

## Open questions

None material. Codex settled the decisions above by delegated design approval.
