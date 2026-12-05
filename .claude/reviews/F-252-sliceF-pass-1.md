F-252 slice F pass 1: 2 defects, 5 smells, 4 nitpicks.

Reviewed commit c0f08638 (`git diff HEAD^ HEAD`) against the slice F extract, the brief t-252m.body and the report at the tail of t-252m/log.txt. Scratch was kept in `.claude/scratch/glm/rev-252-sF-p1` in the main checkout. Every mutation was restored with `git checkout` of the one file it touched. The tree is clean apart from the existing untracked `.venv` and the two `node_modules`. A `target/` appeared at the worktree root during the build chain and was removed.

## Commands run

| Check | Exit |
|---|---|
| `npm test` in tools/bench | 0 (515 tests, 509 pass, 6 skipped) |
| `node --test` on the cursor and MPR work tests | 0 (62 rows) |
| runner self-test, `node src/runners/viewer_cursor_sync.mjs`, bounded | 0. Tier C. MPR 57.3, 48.6, 48.9 ms. Stack 3.6, 2.7, 2.4 ms |
| `python3 scripts/bench_check.py` | 0 (23 subjects) |
| `npm run lint` | 0 |
| `npx tsc --build --force` | 0 |
| `npm run test` | 0 (2036) |
| `bin/ocelli.sh gate docs` | 0 |
| `bin/ocelli.sh gate packages` | 0 |
| `python3 scripts/prose_check.py` | 0 |
| `python3 scripts/guard_census.py` | 0 |
| `python3 scripts/guard_census.py --check-runbook` | 0 (the runbook matches the catalogue) |
| `bin/ocelli.sh wasm`, `wasm-decode`, `wasm-volume`, then the core build | 0 |
| `cursor.mjs` | 1 on the first run, then 0 on three reruns. See the observation |

I also drove the viewer with a probe, `rev-252-sF-p1/probe.mjs`, using the runner's own exports against the release binary:

- Cell 0 holds the 128-slice series before the preset. The page's list order is `uid:2.25.2169000101` (128) then `uid:2.25.2169000201` (8).
- The preset's planes are axial 64, sagittal 128 and coronal 128.
- The MPR exchanges move the targets to exactly the indexes the hand-computed `MPR_PLANES` name. The plane `[60,100]` gives `[60,100]`, and the next two match the same way.
- The stack exchanges scroll the axial target to z = 10, 20 and 30, and draw 5 nodes each time.
- The 128-plane body is 9,306 bytes and takes about 0.1 ms to build.
- `cursorExchange({cell:-1})` returns a Promise that resolves to null, and the hook records it as 1 exchange.

## Defects

### D1. The hook's "no flight, no exchange" filter is dead, because the page's `cursorExchange` is async

The hook is at `viewer_cursor_work.mjs:178-182`:

```js
const flight = exchangeOriginal.call(this, want);
if (flight) record({ dir: "out", kind: "exchange" });
```

`page.html:17179` declares `async function cursorExchange(want)`, so `flight` is always a Promise and always truthy. The early `return null` paths still record an "exchange". These are a source that is not a source, no targets, a source pixel that maps nothing and a clamped point that is null. The probe confirmed it: `{ isPromise: true, resolved: null, recorded: 1 }`.

The comment at lines 154-156 says the opposite: "a call that sweeps and returns no flight is not an exchange".

The unit row `installCursorHooks records an exchange only when the slot's flight exists` (`tests/viewer_cursor_work_test.mjs:232`) stubs a synchronous `(want) => want.flight ?? null` (line 199). It pins a contract the page does not have. That is a test derived from the implementation rather than from the page.

The effect is that one pointer move that ends in a sweep opens a window that never closes. The next real exchange then marks it invalid as "a newer exchange replaced the open one before every target drew", which is a wrong cause. If it is the last event, `takeCursorExchange` waits out its 60 s and throws a timeout instead of a named cause. The runner's positions avoid this path today, and that is why the self-test passes.

Fix:
- Record the start at entry.
- Keep the event only when the returned promise resolves truthy, or mark it on resolution.
- Make the stub an `async` function, as the page's is, so the row goes red against the current hook.

### D2. The recorded figure is a pooled median of two disjoint distributions, and it describes neither configuration

`runCursorSync` (`viewer_cursor_work.mjs:670-674`) passes `[...mpr.run.samples, ...stackRun.samples]`, 80 samples, to `figureFromSamples`. With an even count, `median` (`viewer_work.mjs:33-41`) returns `(sorted[39] + sorted[40]) / 2`.

The stack exchanges cluster around 3 ms and the MPR exchanges around 50 ms on this host. So the figure is the midpoint of the slowest stack sample and the fastest MPR sample. Over the self-test's own six samples, the pooled median is 26.1 ms, a value that neither configuration ever takes. It also moves with the extreme of either cluster rather than with its centre.

The plan (lines 1178-1235) measures "in two configurations" and says "The figure is a median over fresh pages". The subject declares a `series` dimension, and that is the natural key for the two configurations. `subjects.json` and the module header both state the pooled rule, so the error has been carried into the registered definition.

Fix: record one figure per configuration, either as the `series` dimension's two values or as two subjects. Because the subject definition changes, the lead rules on this.

## Smells

### S1. The stack pair's tier is claimed, never observed

`samplesOfRunTier(stack.samples, stack.samples.map(() => mpr.run.tier))` (lines 659-662) is a tautology and cannot mark a stack sample invalid. The stack exchange runs no volume-worker path. Its draw is the page's own stack draw, and `viewer.scroll_rate` declares that path for `["C"]` only.

On a host where the worker resolves tier A, the stack pair's samples would be recorded as tier A. AC23 rejects "a figure on one tier claimed for another". The definition in `subjects.json` says "claimed by the stack pair's samples", so the claim is stated openly, but it is still a claim.

With D2's split this becomes easy to fix: give the stack configuration the tier its own path has, or none, rather than the worker's.

### S2. The classifier and the wait have comparisons that no row reaches

These mutations were each applied alone and the cursor work test file stayed green.

In `stackTargetVerdict`:
- dropping `!entry.viewIndexHeld`

In `mprTargetVerdict`:
- `one.threshold || one.outside` changed to `one.threshold`
- the `movedIndex` finiteness check deleted

In `cursorWaitPage`:
- ignoring `outside`
- ignoring `residencyHeld`
- ignoring `viewIndexHeld`
- `drawn.size >= cells.length` changed to `>= 1`

The guard entry's `limit` says that "the refused and dropped branches of a live wait are proven by the pure rows and by the exchange-wait rows". Only the stack `refused` branch of the wait has a row, so the limit overstates what is covered.

Not covered in node at all, which the limit does declare:
- the per-sample tier mapping at line 647. Mutating it to `tiers[0]` survives.
- the two count checks at lines 664-669. Replacing the stack check with `if (false)` survives.

Fix: add rows for each of these. Alternatively, extract the per-page tier mapping as a pure function, as F-203 did.

### S3. The span's end is the entry to `drawCursor`, not "its layer drawn"

The hook records "drawn" before calling the original (line 221). It records even when:
- `drawCursor` returns early on `!layer || !cursorState.on` (`page.html:17569-17570`)
- its `loadLibrary().then` callback bails on a moved ticket, a remote or signal cell, an empty box, or no lines, which calls `clearCursor`

So a "drawn" event does not prove a drawn layer.

The start has the mirror-image issue. It is stamped after the async function's synchronous prefix has built the body and dispatched the fetch, measured at 0.2 to 0.5 ms after entry.

Both offsets are small today. But the plan defines the span as "the slot sends ... its layer drawn". The end should be read from the layer, for example the cell's `.cursor-layer` holding its circle, or the comment should name what the span actually covers.

### S4. The MPR page relies on the series list's order to put the 128-slice series in cell 0

`openMprPage` (lines 614-627) clicks cell 0 and the preset without choosing a series. The comment says the series comes "from the folder open". `seriesKeyOf` exists precisely so the stack page is "never assumed from file order", but the MPR page does not use it.

The probe shows the order holds today, by UID. If the list's ordering rule changes, the preset would be built over the 8-slice sagittal series. `MPR_PLANES` would then no longer name the planes it was hand-computed for, and the run could still pass while measuring a different workload.

Fix: select the 128-slice series through `seriesKeyOf` before the preset, or assert that cell 0 holds `MPR_COUNT` images.

### S5. One More-page sentence is untrue against the page (AC20)

`more.html` F-252 row: "draws on the plane's own canvas through the cell's display turn".

The cursor draws on the cell's SVG cursor layer, `vp.dom.cursor` (`drawCursor`, `page.html:17568`). The point is placed through the plane's canvas box: `drawCursorMpr` calls `volumePlaneBox` and `volumePlaneClient`, then `volumeReturnPoint`. `use.html`'s "draws through the plane's own canvas box" is correct, and so is the LLD's "on a DOM layer".

Fix: "draws on the cell's cursor layer, placed through the plane's canvas box and the cell's display turn".

Every other changed sentence checked true against `page.html`, `cursor.rs` and the `cursor.mjs` rows:
- the toggle defaults off (`cursorState`, `page.html:1905`)
- a stack `threshold` or `outside` refusal scrolls to the named slice and draws nothing, and a refusal that echoes the shown index only clears (`cursorReply`, and the refusal names at `cursor.rs:159-196`)
- the oblique and edge words and their draw rule (`applyCursorMpr`, `cursorRefusalWords`)
- the remote cut (`cursorSourceKind`, `cursorTargetKind`)
- the full-span glyph against cornerstone's four-arm cross
- F-293 named for the oblique gap

The slice E nitpicks are folded in:
- `use.html`'s oblique sentence now says both answers draw only where the distance and the extent admit a draw. That is true.
- The S1 hold route at `cursor.mjs:712` has the same `try`/`catch` shape as the routes at 1067 and 1149.

## Nitpicks

### N1. Wrong section number in `subjects.json`

The `note` of `viewer.cursor_sync` cites "PS3.3 C.7.4.1.1.1.1". The Frame of Reference UID is in C.7.4.1.1.1, as the module header and the F-203 note both cite. The clause "in the same Frame of Reference UID PS3.3 C.7.4.1.1.1.1 names" also reads oddly.

### N2. The commit subject claims a README change the commit does not make

The subject names "README toolbar list", but `README.md` is not in the diff. `README.md:496` already lists Linked cursor with no key, from slice E (`d35809f2`). That already meets the plan's README item. The commit message should not claim the change.

### N3. Two statements on one line

`viewer_cursor_work.mjs:279` has `const wanted = new Set(expectedCells);  const samples = [];` on one line.

### N4. Off-by-half-a-millimetre doc comment

The `stackSlicePart10` comment says "256 rows cover z 127 down to 0". At 0.5 mm, the last row centre is z = 127 - 255 x 0.5 = -0.5.

## Checked and found sound

### AC21, the tier declaration

`docs/lld/feature-availability.md` has a paragraph in the same shape as F-203's, and the header's F-ID list and date are updated. It answers all three tiers as full, with the attribute-only reasoning. It names the step inheriting F-203's tier row unchanged: tier B's `OrthoError::Upload` and the commit rule, and tier C's `present_cpu_plane`. It names the boundary payload and the headless tier C claim. This matches the plan's "Boundary and tier".

### F-203's `viewer_mpr_work.mjs`

Two changes, neither affecting F-203's behaviour:
- `geometricCtPart10` gains `seriesUid`, `position` and `orientation`. Their defaults are the previous literals: `MPR_SERIES_UID`, `0\0\${index}` and `1\0\0\0\1\0`.
- `ensureVolumeGlueBuilt` is exported. Its body is unchanged.

F-203's runners, its 24 rows and its guard entry are unchanged in behaviour. Its rows are green.

### Other shared files

- `tools/bench/package.json` and `bin/ocelli.sh` each add only the new test file to the exact lists.
- `eslint.config.js` adds one `files` block for the new module.
- `scripts/guards/catalogue.py` adds `bench.viewer-cursor-work` and edits no other entry.
- The runbook is regenerated: `--check-runbook` exits 0.

### The instrument's refusal and cleanup

- An over-budget series is refused before any file, through `ensureMprWorkload`'s `refuseOverResidencyBudget`. Row 114 covers it.
- A failing stack write removes the whole directory. Row 136 covers it.
- `withRun` tears down in `finally` on every path: browser, then viewer by its child handle, then the workload directory.
- Each page closes in a `finally`.
- An MPR page whose tier differs is marked invalid through `samplesOfRunTier`, and `figureFromSamples` then refuses the run.

### Nothing measured is written

No figure, bench record or ledger is written.

## Observation, outside this slice's diff

`cursor.mjs` failed once in four runs. The failure was at `observeMprPreset`, row 16 (`cursor.mjs:1211`): `waitForFunction(() => viewports[1].mprIndex === 10, …, 15000)` timed out. It ran directly after the wasm builds, at a load average of 6.5.

The three reruns were green. Slice F does not touch that block, which belongs to slice E. The coordinator may want that row's bound looked at before the sprint's `viewer-browser` arm runs.
