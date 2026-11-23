# F-280 independent review, pass 1

Reviewer: Claude (independent, read-only). Subject: GLM's one source-only
slice of F-280, base tree `5dfb59f6`, final tree `13cf8d3a`, seven files.
Authority: `.claude/plans/F-280-design.md` whole file. Every line number
below is on the final tree unless the file is named as the base.

Method. Every write to `overrideWindow`, `activePreset`, `windowIndex`,
`draftWindow` and `windowChoice` in the final page.html was listed and
classified. Every new control's expectation was recomputed from HLD 18.2
and 18.3 and from the page's own gesture mapping, not from the control's
comment. The census pin was walked against the classification. GLM could
not run anything, so the controls were read for whether they can pass at
all against the page as written, which is where most of the findings are.

The page.html change is close to the plan and the census holds. The
controls do not: eight of the new browser controls cannot pass against a
correct page, for mechanical reasons the page itself states, and one
existing control goes red on the new D5 behaviour. The gate would be red
on this tree for reasons that are not defects in the entry point.

## Defects

### D1. Every new drag control drags with the scroll tool, not W/L

`page.html:1113` to `1116`, `PROFILES.ocelli.start` is `scroll`, and
`page.html:1130` `PREFS_DEFAULTS.mouseProfile` is `ocelli`, so
`page.html:1426` `let tool = PROFILES[activeProfile].start` starts every
fresh page on the scroll tool. A left-button drag is then
`onPointerMove`'s `mode === "scroll"` arm at `page.html:8619` to `8623`,
which steps `showIndex` once per 24 px, and never the `wl` arm at `8624`.

`window.mjs:1328` `dragBy` presses nothing. The base suite's own drag
controls press `w` first (`window.mjs` base 786, 901, 916, final
`observeHeldPresetDuringDrag` and the region controls). None of the new
controls does: `observeHeldDragThenPreset` 1387, `observeFinalLivePaint`
1735, `observeRefusedDragCommit` 1773, the drag arm of
`observeHeldChoiceAcrossSlice` 1995, `observeCopySurvivesFocusChange`
2131, and arm 1 of `observeKindTransitions` 2252. On AC10 the
`LIVE_PROBE` records no draft paint at all, `settleLive` passes trivially
and `finalLivePaintProblems` reports "the live probe recorded no paints".
On the others the hold tuple never matches and `hold.admitted` times out.

Correct content: `await page.keyboard.press("w")` once per page before
the first `dragBy`, exactly as the base controls do, or click
`#tool-wl`. AC4, AC10, AC12, AC16, AC20 and the kind arms all depend on it.

### D2. The second drag's pair is derived from the wrong origin

`page.html:8479` `const origin = dragWindow(vp);` and `dragWindow` at
`11801` to `11803` returns `vp.draftWindow`, then `vp.shownWindow`, then
`vp.overrideWindow`. After a first drag of (+30, -20) commits and paints
80/460, `shownWindow` is 80/460, so the second drag's origin is 80/460
and its speed is `max(0.5, 460/200) = 2.3` (`page.html:8625`). The
deltas (+50, -40) then give centre 80 + 40 x 2.3 = 172, width
460 + 50 x 2.3 = 575. Under C.11.2.1.2.1, c' 171.5, w' 574, HU 40 draws
((40 - 171.5) / 574 + 0.5) x 255 = 69.08, display 69, and HU -800 is
below c' - w'/2 = -115.5, display 0.

The controls pin 120/500 and 87/0, the single-drag pair from 40/400, in
every place a first drag precedes: `window.mjs:1404` (AC4 tuple), 1789
and 1829 (AC12 tuple and the retry assertion), 2032 and 2049 (AC16 drag
arm tuple and `want`), 2153 and 2184 (AC20 tuple and the copied request
assertion). The tuple's `center: "120"` never matches a request carrying
`172`, so admission times out, and on AC12 the commit is never refused
and the sentence wait times out. AC10 (one drag) is right at 120/500.
GLM's self-review item 6 corrected the held-state wait to 80/460 and left
the commit pair at 120/500 in the same control.

Correct content: either pin 172/575 with greys 69 and 0 and say the
origin is the committed 80/460, or remove the first drag where D8 is
already satisfied (a single drag from 40/400 to 120/500 is undrawn by
construction) and keep 120/500. AC12 needs the first drag for S2's
cache hit, so it takes the first option.

### D3. AC6 and AC17 assume a preset copies as numbers, the page copies it as a preset

`page.html:12329` `const preset = win ? null : source.activePreset;` and
`12341` `chooseWindow(vp, { preset }, { propagate: false });`. A source on
key 3 sends the target a preset token, whose request carries
`X-Ocelli-Window-Preset: bone` (`page.html:6664`) and no centre or width
header. The plan's Approach item 5 says exactly this.

`window.mjs:1521` `boneTuple` requires `preset: ""` and
`center: "300"`, so AC6's hold never admits. `1531` and `1572` wait for
`viewports[1].overrideWindow.center === -600`, which a Lung preset copy
never sets. `heldLinkTargetThenNewerProblems` wants the corner
`WW 1500  WL -600  manual`, but `windowWord` (`page.html:11782` to
`11790`) gives `Lung` for a preset. The aborted half's route at 1548
refuses only requests with a centre header, so `refused` stays 0.
`copyKeepsTargetInvertProblems` at `2113` wants `target.override` 300/1500
LINEAR and corner `manual`. The correct target state is
`activePreset === "bone"`, `overrideWindow === null`, corner
`WW 1500  WL 300  Bone`. The inverted greys 172 and 255 are right.

Correct content: either make the source choice a drag override, which
copies numerically with `from: "manual"` (then D1 and D2 apply), or
assert the preset shape, tuple `{ preset: "bone" }`, target
`activePreset`, corner word `Bone` and `Lung`.

### D4. AC7 waits on a condition the hold itself makes impossible

`window.mjs:1650` `page.waitForFunction(() => inflight.size === 0)` runs
while the stored-default Lung trial is held by the route at 1637. That
trial is `chooseWindow` at `page.html:5256`, which fetches through
`fetchGrey`, and `fetchGrey` registers every non-video request in
`inflight` (`page.html:6608`) until it settles. The held request keeps
`inflight.size >= 1`, the wait times out at 8 s and the control throws.
`settled` (`window.mjs:622`) has the same term, which is why every other
new control calls it only after `hold.release()`.

Correct content: wait for the reader's own request terminal (a
`requestfinished` listener on the Bone-preset request for the file) or
for `activeViewport().activePreset === "bone"` plus `inflight.size === 1`
(the held trial alone), then release.

### D5. AC19's remote pairs assume the facts origin for every drag

`worker.mjs:13` to `17` derive all three drags from 127.5/255. The page's
remote W/L origin is `remoteWindowCandidate(pair, owner)`
(`page.html:3426`, function at `3399` to `3403`), the pending batch's
window when it matches `owner.choice`, else `owner.remoteWindow`. Only
the warm-up starts from the facts. Choice A starts from the published
178.5/318.75 at speed `max(0.5, 318.75/200) = 1.59375` (`page.html:3453`)
and (-40, +30) gives 130.6875/255. Choice B starts from pending A, which
the gate leaves at `pair.batch`, at speed 1.275, and (+20, -10) gives
143.4375/280.5. All are exact in f32. `worker.mjs:210` waits for centre
140.25 and times out at the page's 30 s default, and the gold at `221`,
`[0, 58, 116, 232]`, is for a window the page never reaches.

Correct content for B = 143.4375/280.5 under LINEAR_EXACT: c - w/2 is
3.1875, so stored 0 draws 0, stored 64 draws
((64 - 143.4375) / 280.5 + 0.5) x 255 = 55.28, display 55, stored 128
draws 113.47, display 113, stored 255 draws 228.92, display 229. Or read
the origin from `remoteWindowCandidate` before each drag and derive from
it. GLM's self-review states the facts-origin assumption in its golds
section, so this was not an arithmetic slip, it was the wrong premise.

### D6. The existing auto.mjs abort arm pins the pre-D5 count and goes red

`auto.mjs` base 1200 to 1206 aborts `/series-window` and counts asks, and
1332 to 1333 asserts `seen.asked !== 1` as "a failed request is a
refusal for this open and was asked N times instead of once". The page
now retries a rejected fetch once (`page.html:6294` to `6301`), so the
count is 2 and `bin/ocelli.sh gate viewer-browser` fails on this tree.
The plan's AC9 row names this update. The coordinator excluded auto.mjs
from the slice, so it is the next slice's first item, but it must be
stated as a red gate rather than a deferred row: `wants` 2 for the
abort, and the message rewritten. GLM's new `observeSeriesWindowFailure`
(`window.mjs:1679`) is right on its own and does not remove the conflict.

### D7. The video commit branch commits state it cannot draw after an image move

`page.html:8038` drops the image-identity term from `still()` (D1). The
non-video commit then re-issues `showIndex` (`8075`), which draws the
current image at the committed state. The video branch at `8070` to
`8073` does `(commit(), applyGrey(vp, trialGrey, image))`, and
`applyGrey` returns false when `image !== currentImage(vp)`
(`page.html:6046`). On a video series where the stack moved during a
trial, the four fields commit, nothing is drawn, no `showIndex` runs, the
copy is skipped and the function returns false. The state then names a
window the screen does not show, the plan's "The shown window is the
drawn window" invariant broken on one path. Before this story the
identity term made the branch unreachable with a moved image.

Correct content: when `currentImage(vp) !== image`, take the non-video
path, `commit(); showIndex(vp, vp.viewIndex);`, or keep the identity
term for video trials alone and declare it under "What the specification
does not cover". GLM's self-review says "video keeps today's discipline",
which is true only because `applyGrey` refuses, and the refusal leaves
the state committed.

## Smells

### S1. Two epochs on the remote path, and the entry point's is dead

`remoteChooseWindow` bumps `vp.windowChoice` at `page.html:8099`, `8108`
and `8116`. Nothing on the remote path reads it. The batch captures
F-202's `owner.choice` (`remoteQueueBatch` 3540 to 3543, `remoteNextChoice`
3519 to 3530) and the flush compares that (`3590` to `3593`). The plan
says "F-202's own late-request guard is superseded by the entry point's
epoch" and "No new epoch field, `vp.windowChoice` stays the only choice
epoch". Neither is what landed. Behaviour is right, because
`owner.choice` does the work, and the bump is harmless. The lead should
rule: capture `vp.windowChoice` into the batch and compare it at flush
(one epoch), or drop the three bumps and record `owner.choice` as the
remote epoch. `docs/lld/viewport.md:170` to `173` currently reads as the
first while the code is the second.

### S2. AC19 cannot go red against the wrong implementation it names

`pair.batch` is one slot replaced at queue time (`page.html:3541`). A
newer choice overwrites the older batch before any flush, so removing
the `batch.choice !== batch.owner.choice` term at `3593` leaves
`worker.mjs` green. To exercise the flush check, bump `owner.choice`
without replacing the batch while the gate holds, for example a remote
frame step (`remoteNextChoice` callers at 2687, 2930, 2982, 2991, 3136,
3155), then release and assert the held batch never dispatches.

### S3. The census is set membership, not the plan's "exactly"

`preview.rs:9711` to `9738` sums each token's count over nine bodies and
compares with the page total. A new `vp.windowIndex = 0` inside
`setActive` or `onPointerUp`, or an unguarded four-field clear added to
`resetView`, passes. The plan's AC18 says each assignment "appears in
exactly the declared functions". Correct content: a per-body expected
count (chooseWindow 1/1/1/1, loadSeries 1/1/1/1, showIndex 1/1/2/1,
resetView 1/0/1/1 plus the draft, onPointerMove, onPointerUp, setLayout,
setActive and remotePrepareActivation one draft write each). The
separate onPointerUp override refusal at `preview.rs:991` covers the one
regression the plan feared most.

### S4. remoteChoosePreset lost its stale-owner identity check

Base `remoteChoosePreset` refused unless `remoteStillOwner(owner, pair)`
held for the owner the button captured. Final `page.html:2566` to `2570`
passes only `owner.vp`, and `remoteChooseWindow` at `8090` to `8092`
reads the global `remoteOwner` and compares `.vp`. A preset button built
for an earlier owner (`2561`) can apply its id against a newer owner's
catalogue on the same viewport until `remoteSyncPresets` rebuilds. Pass
the owner through `options` and refuse when `owner !== remoteOwner`.

### S5. The kind arm's colour drag origin is unverified

`window.mjs:2334` derives 179.2/320 from `dragWindow`'s colour default
128/256 (`page.html:11805`), but `dragWindow` reads `vp.shownWindow`
first (`11802`), which a colour draw sets from the reply's
`X-Ocelli-Window-Center` (`page.html:6076`, serve.rs 3173). The expected
override depends on what the process reports for an RGB frame, which the
control does not read. GLM flagged the residual. Read
`dragWindow(activeViewport())` before the drag and derive from it. D1
applies to this arm too.

### S6. Documentation claims to tighten

`docs/lld/series-open.md:55` says "only a new open clears the recorded
refusal", but `dropCache` (`page.html:6148`) clears `seriesWindowRefused`
and `preview.rs:9591` pins that. `docs/lld/viewport.md:164` to `166`
says every write outside the commit block is "tied to a load token or an
image change", while `remotePrepareActivation`'s draft clear
(`page.html:2196`) is tied to remote activation and the census declares
it (`preview.rs:9716`). The plan's D9 list needs that row. The README
sentence at `README.md:463` to `466` is right.

## Nits

- N1. `page.html:6297` rethrows `AbortError` from a `fetch` that carries
  no signal, dead branch.
- N2. `page.html:3459` to `3469`, a refused remote window no longer
  returns before `gesture.x`, `gesture.y` and `gesture.choice` update.
  Harmless, `owner.choice` did not move, but the base returned early.
- N3. `page.html:8112` lowercases `fn` before `remoteNormalizeWindow`,
  which the base refused for a non-lowercase name. Unreachable today,
  not in the plan.
- N4. `preview.rs:987` needle `"vp.draftWindow = null;"` matches nine
  sites on the page, so it pins nothing by itself. The override refusal
  at 991 carries the intent.
- N5. GLM's moved-citation table: the repaint it places at 8141 is at
  `page.html:8161`, the region commit it places at 8270 is at 8268. The
  rest spot-checked right (serve.rs 2843 to 2848, preview.rs 524, 976,
  1160, 9601, 9702).

## The seven questions

1. **Entry point and census.** Writes on the final tree: `overrideWindow`
   at 5230 (loadSeries), 5877 (showIndex colour kind), 7811 (resetView
   undrawable), 8063 (commit). `activePreset` at 5232, 5879, 5895
   (preset-not-offered), 7812, 8064. `windowIndex` at 5233, 5880, 7813,
   8065. `draftWindow` at 2196 (remotePrepareActivation), 5231, 5878,
   7799 (resetView declared clear), 8066, 8626 (onPointerMove draft),
   8712 (onPointerUp declared clear), 11959 (setLayout), 12024 (setActive).
   Every one is the commit block or a D9 reset, plus F-202's activation
   clear. `copyWindow` writes none (12321 to 12356). `resetViewports`
   keeps `Object.assign(vp, fresh)` at 7663. The census counts exactly
   this set, with the S3 caveat. The commit rule at 8038 is D1's shape.
2. **Commit rule and transcriptions.** Late reply dropped by the epoch,
   yes. D6 guard at 8044. D7, copies build `next` from the window only.
   D5, `askSeriesWindow` 6289 to 6329 retries once on a rejected fetch
   or a non-busy 5xx, 503 busy keeps its own loop, 4xx and the exhausted
   410 return null, `seriesWindowRefused.add` stays twice in
   `ensureSeriesWindow`. The remote fold writes no local field and draws
   nothing locally (8089 to 8125), keeping F-202's rule. AC19's pending
   batch drop is F-202's single slot plus `owner.choice`, see S1 and S2.
   D7's video branch is the one hole.
3. **Controls.** Golds recomputed: 128/0, 236/94, 83/0, 106/0, 87/0,
   172/255 all agree with 18.2 and 18.3 for the pairs named. The pairs
   themselves are wrong where a first drag or a committed origin precedes
   (D2, D5), the drag is not a W/L drag (D1), the copy shape is wrong (D3)
   and AC7 deadlocks (D4). AC5, AC9, AC11, AC13, AC15 and the colour
   region arm read as runnable. Reuse of `observeHeldLoad`,
   `observeOutOfOrderPresets` and the preferences hold cases is real,
   they are unchanged on the tree.
4. **preview.rs pins.** The copyWindow pin (524 to 546), the amendment 5
   needle (976 to 993), the propagation pin (1160), the reset pin (9601
   to 9609) and the census (9702 to 9812) match D4's list and the new
   shape. The census goes red on a write in any undeclared function and
   not on one inside a declared body (S3).
5. **Remote fold against composed F-202.** The routing table's three
   window entries, drag (3459), presets (2570 via chooseRow 7984) and
   Reset's window part (3509), route through `chooseWindow` and dispatch
   through `remoteReplayView` unchanged. The camera and invert resets
   ride the same batch as before. The guards are re-evaluated once more
   inside `remoteChooseWindow`, which cannot fail between the two
   synchronous checks. S4 is the one semantic change.
6. **Documentation.** README and the two LLDs were written in the slice
   rather than at completion, which the current-docs rule permits.
   Content matches the tree except S1's wording and S6.
7. **GLM's open questions.** The relocations (AC7, AC9, AC11, AC15, AC3's
   colour arm) are the coordinator's. The D9 replacement case in
   window-link.mjs is a lead ruling already made and is simply unwritten.
   AC15's reproduce-first step is OQ4's and belongs to whoever first runs
   the probe, then the lead picks (a) or (c). The auto.mjs abort arm is
   not a relocation question, it is D6.

7D/6S/5N
