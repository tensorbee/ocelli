# F-313, A slice changed during a segmentation edit repaints at the edit's revision

**Status**: approved
**Epic ref**: filed by the lead with the backlog row
**Sprint**: S52
**Estimate**: 1w (provisional, about 1 day of work)

## Normative source, transcribed

### The operator's ruling

Quoted as relayed for this story:

> The operator ruled it fixed in S52. It predates S52.

The rule this plan holds the page to, as the lead wrote it: a `seg-stale` refusal of the visible slice's preview is retried once with the current revision, or the visible slice is redrawn when the edit's revision lands. No stale picture stays on screen without either a repaint or a named fault.

### CLAUDE.md, the thing to hold in mind

> The dangerous defect here is not the crash, it is the pixel that is quietly wrong.

### The native contract, `examples/folder-viewer/src/seg_edit.rs`

`SegEditError::Stale` is `#[error("the edit names a stale revision or source generation")]` and maps to `(409, "seg-stale")`. The native session holds one current revision. A preview naming any other revision through `X-Ocelli-Seg-Edit` is refused, so a preview sent under revision R after the session committed R+1 is refused by contract, and the page owns the recovery.

### The page contract, `examples/folder-viewer/src/page.html`

- `cacheKey` ends in `edit:<revision>` while a session is visible, and `pumpMain` paints a reply only under the key it captured.
- `runSegEdit` sets `session.revision` only after `requestSegEdit` has awaited `response.json()`. It then calls `redrawSegSession(session)` only when `stillVisible() || historyStep`, and `stillVisible()` is false once the edit's own cell changed slice.
- `pumpMain`'s catch writes a `SegEdit` error to the editor notice and stops. It retries only when `moved()` is true, which needs the revision to have landed before the refusal is handled.

## Problem and reproducer

Change slice while a `/seg-edit` is in flight. The native session has committed R+1, the page still names R, and the new slice's `POST /preview` goes out with `X-Ocelli-Seg-Edit: R`. Two outcomes, both silent:

1. **Refused.** The preview gets `409 seg-stale`. The revision has not landed, so `moved()` is false and `pumpMain` writes the refusal to the editor notice and stops. The reply then lands, `stillVisible()` is false, nothing redraws, and the slice never repaints. `segmentation.mjs --editing` hangs on this host at the slice step after **Apply segment label**, 2 of 2 standalone, with the network log `POST /preview 409 seg-stale` before `POST /seg-edit 200` (diagnosis log `seg4.log`).
2. **Drawn before the commit.** The new slice's preview reaches the native session before the edit commits, so it is drawn at R and painted. The reply lands, nothing redraws, and the slice keeps R's picture under a key the viewport no longer names, with no notice at all. A preview naming an edit revision is never taken from the grey cache (`fetchGrey` sends it straight to `requestGrey`), so this is the only way an old-revision picture reaches the screen.

The mechanism is proved by forcing the ordering. For outcome 1 the test holds the `/seg-edit` reply in the browser after the native commit and presses the arrow key inside that window: the unfixed page shows `409 seg-stale` on the new slice's preview and then never paints it. The reply is released only after the refused body has been read and the page has acted on it, observed as `vp.segStaleWait` for the wanted index or, without the retry, the refusal in the editor notice (review pass 1, D1). For outcome 2 the test holds the `/seg-edit` request before it reaches the native session.

## What the specification does not cover

DICOM says nothing about an interactive edit's revision. The decisions are this plan's:

1. **Retry once after the edit settles.** A `seg-stale` refusal in `pumpMain`, while an edit job for the same series' session is in flight, waits for that job's `settled` promise and asks again under the key the viewport now names. Once per refused key, so each wanted slice and view state gets its own retry (review pass 1, N1). A second refusal of the same key shows its named notice as today. The wait is `segStaleWait`, which also ends when the viewport's main signal aborts, so navigation, a replacement folder's first draw and page exit are never held up by the edit (review pass 1, N2). It is bounded by `SEG_STALE_WAIT_MS`, 30 seconds, and past it the refusal is shown by name. No existing page timeout bounds a native round trip, `CHECKS_DELAY_MS` and `HISTOGRAM_SETTLE_MS` are 300 ms debounces, so the constant is new. The armed test flag `ocelli-test-seg-stale-wait`, one of `REMOTE_TEST_FLAG_NAMES` under `OCELLI_TEST_ARMING`, shortens it to one second, and an unarmed page always waits 30 seconds (review pass 2, S1). When the bound lapses, the pump checks `moved()` first: a state change that re-entered the pump without aborting the main signal, an interpolation trial, an owed draw or a display re-ask, is owed its own draw, so the pump asks again under the new key instead of naming a refusal for the old one (review pass 2, N1). A seg-stale refusal the pump writes to the notice is remembered in `segStaleNotice`, and the next accepted paint of that viewport under another key clears it, so a late edit's repaint does not sit under a refusal that no longer holds (review pass 2, N2). `vp.segStaleWait` names the job and the wanted index while the wait stands. A refusal with no edit in flight keeps today's notice, because then the page is stale for a reason no reply will cure.
2. **Redraw on landing.** `runSegEdit` calls `redrawSegSession` whenever a reply's revision is adopted, not only while the edit's own frame is still shown. Every shown viewport of the series whose key can carry an edit revision names the new revision from that moment, so each one's picture is stale until redrawn. The redraw filters on `segEditKeyed(vp)`, the predicate `segEditRevision` itself uses, not on `segEditorReason`, so a second cell of the series in Linear, 1:1 or under a presentation state is redrawn too (review pass 1, S1). The notice and the selected segment still follow `stillVisible()`, because they describe the edit's own frame.
3. **The refusal code** rides the thrown error as `error.code`, so the retry matches `seg-stale` and never parses the message.

Rejected: setting `session.revision` before `response.json()` (the reply has not been validated yet, and a refused edit would leave the page naming a revision the session never committed), and blocking navigation while an edit is in flight (frame navigation is deliberately left free of canvas gestures, `onPointerDown`).

## Scope, API and compatibility

In scope: `examples/folder-viewer/src/page.html` (`requestGrey`'s seg refusal, `pumpMain`'s `SegEdit` catch, `segStaleWait`, `SEG_STALE_WAIT_MS` and its armed test flag, `segStaleNotice`, `segEditKeyed`, `redrawSegSession`'s filter, `runSegEdit`'s redraw), `examples/folder-viewer/tests/browser/segmentation.mjs` (the editing workflow), `docs/lld/feature-availability.md`, `examples/folder-viewer/src/use.html`.

Non-goals: no native route change, no new refusal code, no change to the acquired SEG overlay path, which has its own revision and its own `seg-stale` handling in `applyAcquiredSeg`.

## Numbered acceptance inventory

| AC | Observable result | Evidence | Mutation that must turn it red | Owner |
|----|-------------------|----------|-------------------------------|-------|
| AC1 | With the label edit's reply held after the native commit, the next slice's preview is refused `409 seg-stale`, and once the reply lands the slice is painted under the key the viewport names, with no `seg-stale` text in the editor notice | `segmentation.mjs --editing`, the F-313 AC1 block in `editingWorkflow` | removing the retry in `pumpMain` (the notice keeps the refusal), and removing both fixes (the paint never comes) | implementation |
| AC2 | With an edit from slice 0 held before the native commit, the return to slice 1 is painted at the old revision, and once the reply lands slice 1 is repainted under the new revision's key | `segmentation.mjs --editing`, the F-313 AC2 block | restoring the `stillVisible() || historyStep` gate on `redrawSegSession` | implementation |
| AC4 | A second slice change while the pump waits sends its own preview, refused before the reply is released, and the retry for the second slice is its own | the F-313 AC1 block, second `pressDuringEdit` | removing the abort listener in `segStaleWait`, scoping the retry to the pump run | implementation |
| AC5 | A second cell of the same series in 1:1 display is redrawn under the new revision's key after an edit from the first cell | the F-313 S1 block at the end of `editingWorkflow` | filtering `redrawSegSession` on `segEditorReason` | implementation |
| AC6 | With a pump parked on a held edit, a replacement folder's first draw completes before the reply is released | the F-313 N2 block | removing the abort listener in `segStaleWait` (shares its listener with AC4) | implementation |
| AC7 | On an armed page with the bound shortened to one second, a wait past the bound ends in the named `seg-stale` refusal with no wait standing, while the edit's reply is still held. An unarmed page reads `SEG_STALE_WAIT_MS` as 30000 even with the flag in its query | `editingStaleBound` in `segmentation.mjs`, run by `--editing` | removing the timer in `segStaleWait`, breaking on timeout without the notice | implementation |
| AC8 | A view state change during the wait that does not abort the main signal makes the lapsed bound ask again under the new key, observed as a second `seg-stale` refusal carrying `X-Ocelli-Invert: 1`. The test sets the viewport's `invert` field directly, standing in for the pump re-entry paths, which this fixture does not drive while the edit overlay is shown | `editingStaleBound` | dropping `|| moved()` on the timeout path | implementation |
| AC9 | After the timed-out refusal, the reply's landing repaints the slice under the new key and the notice no longer names `seg-stale` | `editingStaleBound` | removing the clear in `pumpMain` | implementation |
| AC3 | The existing editing workflow still passes end to end, its retired-reply case included | `segmentation.mjs --editing`, five standalone runs | a redraw that adopts a retired session's reply in a replacement folder | implementation |

## Boundary and tier

Shell only. No command, byte or event crosses the wasm boundary differently. The native preview draws the same pixels in every tier, so the rows hold for A, B and C alike, and the browser test runs Tier C.

## Tests

The regression is in the existing editing workflow, which already holds a `/seg-edit` reply through `page.route` for its retired-reply case. The new blocks use the same technique through one helper, `holdEditReply(beforeCommit)`. By default `route.fetch()` lets the native session commit and `route.fulfill` is held until release. With `beforeCommit` the request itself is held before `route.fetch()`.

## Deviations

None.

## LLD impact

`docs/lld/feature-availability.md`, segmentation editing: one paragraph on the revision a slice change sees while an edit is in flight.

## User-facing documentation impact

`examples/folder-viewer/src/use.html`, segmentation editing: changing slice during an edit shows the new slice at the edit's result. `more.html` describes no flow this changes. README unchanged.

## Open questions

None.
