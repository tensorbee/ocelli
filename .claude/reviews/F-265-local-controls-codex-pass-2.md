# F-265 local controls repair independent review, pass 2

Result: 0 defects, 0 smells, 0 nitpicks. The five pass 1 findings are closed in the reviewed source. Approvable for this bounded controls repair, subject to the coordinator's execution evidence and remaining story acceptance.

Reviewed immutable tree `ca7a821d6f45661ef81d74c722dabb2964200389` over `a22489df77fadadda5e3ed8684295ae1fb277e8b`. Exactly three paths change, with 199 insertions and 18 deletions:

| Path | Reviewed blob |
| --- | --- |
| `examples/folder-viewer/src/page.html` | `5a661a5b4f938d7809f2999734893c0f696959eb` |
| `examples/folder-viewer/src/page-waveform.test.ts` | `0f8b962c48e617d12306d17323654f6d3a8ab0c9` |
| `examples/folder-viewer/tests/browser/waveform.mjs` | `d87bfbbb1f91cac675704f4945c1da50f9494485` |

Authority: canonical F-265 design blob `d9bdce910baa9e92d2354fa42fb28e15bcd882f3`, particularly Scope7 and AC16, AC17, AC19, AC20. Read the pass 1 review and `/private/tmp/F265-local-controls-repair-handoff.md`. No tolerance or normative wheel rule changed.

## Closure of the five findings

1. **D1, continuous wheel magnitude, closed.** `signalWheel` at page.html:4540 uses `2 ** (-event.deltaY / 400)` and retains finite positive factor/candidate validation, the pointer time anchor and Ctrl precedence. The CPU axis golds now use negative400 for doubling, with an independent negative1 control that rejects sign-only logic. Browser source likewise preserves the axis golds at negative400 and separately asserts the literal negative1 factor `1.001734370234696`. These are the approved mathematical values, not a tolerance change.

2. **D2, hover ownership, closed.** `onPointerMove` distinguishes an exact pointer/epoch captured gesture from ordinary hover. Only the former routes directly to the active waveform outside its canvas. Ordinary hover uses `viewportAt` and `pointReadout`, clears the active waveform's stale text when over another cell, and allows the other image's normal path. The actual onPointerMove controls cover both cross-cell ordinary dispatch and the captured pan leaving its canvas. `pointReadout` at :7538 also retires image cross/magnifier authority when entering a waveform.

3. **D3, channel name, closed.** `signalReadout` at :4531 renders the shared result's channel using its retained header label, followed by absolute sample time, calibrated value and optional unit. No-sample and empty-unit behavior remain. A literal source-offset control asserts `II: 0.25 s, 0.5 mV`, and the calibrated endpoint control asserts `II: 1 s, -1.5 mV`. No independent JavaScript calibration or time-index calculation was introduced.

4. **D4, stale point text after geometry changes, closed.** `signalClearCaliper` at :4511 now clears both point and caliper text. Wheel, amplitude and channel visibility use it. Pan at :4572 clears the point text after changing the view rather than leaving an old-mapping value. Resize in `queueSignalDraw` at :4755 clears point text before the new draw. Caliper move separately recomputes the current point while retaining the shared start-lane delta provider. Controls begin with actual nonempty text and cover time zoom, pan, amplitude, visibility and resize.

5. **D5, hidden pending readiness and ownership, closed.** Actual `setLayout` at :9724 retires waveform ownership before invalidating its load token. A prepared first draw resolves false, cancels its RAF and drops the record/context. A pre-preparation fetch is aborted through the existing request owner. The keep-record branch is limited to an already displayed, ready, exact current source, using `signalCurrent(..., true)` solely to qualify the synchronous hide transition. Only that owner receives the new load token. Hidden cells otherwise fail `signalCurrent` at :4635. Changed posted identity does not qualify for retention. Reveal uses the existing held source path without reparse/refetch. This follows the coordinator's explicit committed-record retention ruling while retiring all pending first-draw ownership.

## Additional consumer and browser source checks

The held hide/reveal control checks the same view/record, cancelled RAF, hidden controls, epoch increment, old listener rejection after reveal and one total fetch/parse/prepare. `syncSignalControls` captures the signal epoch, so retaining an owner across hide or remote suspension cannot revive detached listeners from its former input lifetime. Existing full retirement clears capture, overlay, caliper and point state. The strict source guard still checks current image, frame index, open/changed state, posted identity and remote ownership.

The new hidden-source controls distinguish a current committed source from one whose posted ID changed and from a pending fetch. The readiness diagnostic invokes the actual layout function with the first RAF held. This tests the previously missing composition rather than replacing retirement with a mocked result. Geometry and view mutations remain outside RAF. Draw/point/caliper math still uses the existing shared waveform implementation.

The browser delta only repairs wheel events and adds the small-magnitude discriminator. Previous trace, caliper and image-return golds remain. The caliper's literal501-sample,500Hz endpoints support absolute1s and2mV, and adding the channel to point text does not change its distinct caliper output. These updated browser additions remain an unexecuted source preflight for this review. They do not establish actual controls, physical gesture, resize or whole F-265 acceptance.

The author reports370 focused CPU controls and static checks passing, plus the five independently supplied former-failure controls passing against the repair. These are attributed execution receipts, not runs performed by this reviewer. Earlier failed setup attempts and the previous a224 failure identity remain preserved in the handoff. This report does not relabel prior browser receipts as evidence for ca7.

Read-only source review through exact Git objects. No code, worktree or index mutation, builds, tests, browser, native, security, performance, measurement, GLM or nested-agent execution. Only this requested review report was written.
