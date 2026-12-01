F-252 slice F pass 2: 3 defects, 2 smells, 2 nitpicks.

Reviewed commit 66beef3f (`git diff HEAD^ HEAD`) against pass 1, the lead rulings after slice F review pass 1 (2026-12-01), the slice F extract and the implementer's report at the tail of `t-252n/log.txt`. Scratch is in `.claude/scratch/glm/rev-252-sF-p2` in the main checkout. Every mutation and probe edit was restored with `git checkout` of the one file it touched. The tree is clean apart from the existing untracked `.venv` and the two `node_modules`. No `target/` appeared at the worktree root.

## Commands run

| Check | Exit |
|---|---|
| Build chain: `bin/ocelli.sh wasm`, `wasm-decode`, `wasm-volume`, `npm run build --workspace @ocelli/core` | 0 |
| `cursor.mjs` three times right after the chain, load average 5.8, 5.0, 4.1 | 0, 0, 0 |
| `npm test` in tools/bench | 0 (529 tests, 523 pass, 6 skipped) |
| runner self-test, `node src/runners/viewer_cursor_sync.mjs` | 0. Tier C. MPR 62, 132.9, 57 ms. Stack 7.2, 27.1, 8.1 ms |
| `node src/runners/viewer_mpr_plane_step.mjs` | 1, twice. See D3 |
| `python3 scripts/bench_check.py` | 0 (23 subjects) |
| `npm run lint` | 0 |
| `npx tsc --build --force` | 0 |
| `npm run test` | 0 (2036) |
| `bin/ocelli.sh gate docs` | 0 |
| `bin/ocelli.sh gate packages` | 0 |
| `python3 scripts/prose_check.py` | 0 |
| `python3 scripts/guard_census.py` and `--check-runbook` | 0, 0. The runbook matches the catalogue |

## Rulings checked

### D1, closed

The hook pushes the exchange at its own entry and splices it when the page's promise resolves falsy. The unit row's stub is `async`, as the page's `cursorExchange` (`page.html:17179`) is.

Driven in the real viewer with `rev-252-sF-p2/probe.mjs`:
- A 1 by 1 page with the toggle on. Four pointer moves over the only cell have no target, so each exchange sweeps and resolves null. Recorded exchanges: 0.
- `cursorExchange({cell: -1})` returns a Promise that resolves null. Recorded exchanges: 0.
- With the hook reverted to `if (flight) record(...)`: 4 and then 5 recorded exchanges for the same moves. The unit row `records an exchange only when the page's async flight resolves truthy` goes red.
- Moving the stamp after the original's call also turns that row red.

### D2, the figure is split, but the recorded shape cannot be recorded. See D1 below

`cursorSyncRunsOf` returns one median per configuration, keyed `mpr-preset` and `stack-pair`, and no pooled figure exists. These mutations each turn rows red:
- recording the pooled median as the MPR figure
- dropping one key

`tools/bench/run.mjs` changes only `print`. A keyed object value is printed as `key=figure` pairs. Every other value takes the old branch unchanged. Checked by extracting `print` from HEAD^ and HEAD and running both over one record with:
- a number
- zero
- null
- an incomparable entry
- an unavailable entry

The output is byte-identical. `run.mjs --list` from both revisions is also byte-identical. The plane-step runner and every module it imports are byte-identical between HEAD^ and HEAD, so that subject's output shape cannot have moved with this commit.

`bench_check.py` is unchanged and not weakened. But it does not accept the new shape. See D1.

### S1, closed with a declaration

`observeStackTier` reads the stack page's painted cells and returns C. The probe shows both painted cells hold a `CanvasRenderingContext2D`. A mutation that has the stack configuration borrow `mpr.tiers` turns two rows red. See N1.

### S2, closed

All seven of pass 1's surviving mutations now go red, each on its own new row:
- `!entry.viewIndexHeld` in `stackTargetVerdict`
- the outside flag in `mprTargetVerdict`
- the `movedIndex` finiteness check
- the wait ignoring outside
- the wait ignoring `residencyHeld`
- the wait ignoring `viewIndexHeld`
- `drawn.size >= 1`

The per-page tier mapping pinned to `tiers[0]` also goes red. The guard limit still overstates one thing. See S1 below.

### S3, closed

The hook wraps the cell's cursor layer's `replaceChildren`. The page lands the glyph there (`page.html:17602`), and `clearCursor` calls it with no node (`:17617`).

In the probe, one live stack exchange recorded one `drawn` for cell 1, and the layer held one circle and was not hidden.

These mutations each turn the no-draw row red:
- recording at the call
- recording on an empty replace

### S4, closed

`openMprPage` selects the series with `seriesKeyOf(page, MPR_COUNT)` before the preset. The self-test's MPR page completes on it. See N2.

### S5, N1, N3, N4, closed

- `more.html` now says the cursor draws on the cell's cursor layer, placed through the plane's canvas box. That is true against `drawCursorMpr` and `drawCursor`.
- `subjects.json` cites C.7.4.1.1.1.
- Line 279 is two statements on two lines.
- The comment gives -0.5, and 127 - 0.5 x 255 = -0.5.

### Nothing measured is written

The diff touches no baseline, bench record, tolerance or ledger.

## Defects

### D1. The per-configuration value is an object that the recording path refuses and the comparison throws on

`runCursorSync` returns `value: { "mpr-preset": m, "stack-pair": s }`. The harness has no per-dimension value. `dimensions` is a label in `subjects.json`, and every consumer of a value reads a number.

I drove the shape through the real functions (`rev-252-sF-p2/keyed.mjs`):
- `acceptRecord` writes the object into a baseline unchecked.
- `scripts/bench_check.py`'s `check_baseline` then refuses it: "the viewer.cursor_sync entry on host class ... has value {'mpr-preset': 49, 'stack-pair': 3}" (`bench_check.py:335-338`).
- `compareRecord` throws "a baseline of [object Object] cannot carry a fractional tolerance" (`record.mjs:124-128`).

`bench_check.py` passes today only because no baseline entry exists. So the end-of-sprint batch's `--accept` would produce a file the floor gate refuses, and `--compare` would throw.

Other problems with the shape:
- The record's `instrument.tier` is still the MPR configuration's tier alone (`runCursorSync`), and `sameInstrument` reads the instrument for the whole entry. On a host where the worker resolves A, the stack-pair figure would be compared under tier A.
- The implementer flagged the comparison half in the report, but the subject now registers a recorded shape the harness cannot hold.

Fix, a lead decision because it is a subject definition or shared-harness change. Either:
- register two subjects, one scalar figure each, which needs no harness change, or
- teach `record.mjs` and `bench_check.py` a keyed value, with every key a finite number, a tolerance and its provenance per key, and the instrument tier per key, plus rows for each.

### D2. `cursor.mjs` row 16's flake is a race, and the fix round left it in place

The implementer's assumption is right about which wait failed, and I confirmed it. At c0f08638, line 1217 is the drawn-dot read-back wait, not the `mprIndex === 10` wait that pass 1 quoted.

The cause is not the bound:
- The row releases `__releaseFactsFor(1)` (`cursor.mjs:1216`) once the plane-11 message has been posted (`:1215`).
- It never waits for the plane-10 facts reply to be held.
- `__releaseFactsFor` returns false when nothing is held (`:265-267`), and the row ignores that return.
- Under load the worker's reply lands after the release, stays held for good, the deferred draw never fires, and the dot wait times out at 15 s.

Shown by probe, each edit restored:
- Delaying the held push by 1.5 s while row 16 holds reproduces pass 1's failure exactly: `TimeoutError` at `observeMprPreset (cursor.mjs:1218:16)`, one line lower because of the probe's one inserted line.
- Adding `await page.waitForFunction(() => window.__factsHeld.some((item) => item.body && item.body.viewport === 1), null, { timeout: 15000 })` before the release makes the whole file pass with the same 1.5 s delay in place.

Five green runs, the implementer's, and three green runs, mine, do not show the race is gone.

Fix:
- Wait for the held reply before each `__releaseFactsFor` (lines 1216 and 1236).
- Fail by name when the release returns false.

### D3. F-252's E1 change to `volumePlaneReply` breaks both F-203 bench subjects. Found by this pass's comparison run, outside 66beef3f's diff

d46369a3 (slice E1) changed the page's signature to `volumePlaneReply(vp, generation, mode, index, reply)` (`page.html:18619`, caller `:18609`).

F-203's `installMprHooks` (`viewer_mpr_work.mjs:280-290`) still wraps and forwards `(vp, generation, reply)`. The page therefore receives the facts reply as `mode`, with no index and no reply, refuses it, and shows "The volume route refused the request." The hook records `consumed` with `ok: false`, which `waitForFirstFacts` handles in neither branch, so it waits out its 180 s.

Evidence:
- `viewer_mpr_plane_step.mjs`'s self-test fails that way twice on this tree.
- The probe `rev-252-sF-p2/stepprobe.mjs` shows one `facts` in and one `consumed` refused.
- Forwarding `...rest` in the hook makes the self-test pass: 138.7, 72.5, 73.1 ms, tier C, restored after.

`viewer.mpr_first_plane` shares the hook. The F-203 unit rows stay green because their stubs call with three arguments.

The cursor subject's note says the batch re-measures `viewer.mpr_plane_step` beside it, so that batch would fail on both F-203 subjects. The cursor module's own hooks match the page's current signatures.

Fix:
- Forward every argument in F-203's hook and read the reply from the page's actual position.
- Make the cursor hooks forward `...args` too, so the next signature change cannot drop an argument silently.
- Add a row whose stub has the page's five-argument shape.

## Smells

### S1. The guard limit says the self-test reaches the stack route's tier read, and it does not

The limit says the self-test "reaches ... the stack route's own tier read". The `selfTest` branch of `measureCursorSync` calls only `openStackPairPage` and `takeStackExchanges`. `observeStackTier` is called only from `runStackPair`, which only the recorded run reaches.

So the live tier read, its refusal claim and `cursorSyncRunsOf` over real pages run first in the end-of-sprint batch. The ruling asked that the limit "names only what its rows drive".

Fix: either call `observeStackTier` in the self-test and return the per-configuration tiers, or drop the clause.

### S2. The D1 splice shifts positions in a log the wait reads by position

`takeCursorExchange` takes `baseline = __cursorEvents.length` before the move, and both the wait and `cursorExchangeSamplesOf` slice from that index. A falsy resolution that lands after the baseline was read splices an earlier entry. The live exchange then falls before the baseline, and its draw pairs with nothing.

`rev-252-sF-p2/splice.mjs` drives `installCursorHooks` with:
1. a dead-ticket flight that resolves false late
2. a live exchange
3. its draw

The result is `samples: []`, so `takeCursorExchange` would reject with no named cause. The runner does not reach this today, because it waits out every exchange and a stack exchange resolves false only when its ticket dies. But the log is append-only everywhere else.

Fix: mark the entry, for example `kept: false`, or append a void event that the classifier skips, rather than removing it.

## Nitpicks

### N1. `observeStackTier` checks only that a context exists

It checks `vp.viewContext` for truthiness, not that the context is a `CanvasRenderingContext2D`. It then returns the constant C. The read would accept any context, so "draws through the page's 2d raster" is asserted more weakly than the definition states.

### N2. The MPR page's paint wait is not tied to the selection

After the series click, `openMprPage` waits for `viewports[0].paintedImage`. That is already true from the folder open when cell 0 holds any series. Waiting on `viewports[0].seriesKey === volumeKey` together with the paint would tie the wait to the selection it follows.

## Observation, outside this slice

The page's `sendCursor` (`page.html:17107-17108`) has D1's shape: `if (!flight) return;` after the async `cursorExchange` never returns early. A null exchange sets `busy` and clears it in the `.then`. That is harmless today but dead code.
