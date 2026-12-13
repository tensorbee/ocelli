# F-306 review, implementation, pass 1

**Reviewed**: the staged change set in `/data/projects/ocelli-f306` (branch `work/f-306-claude`) against HEAD `e087b1ab`, staged tree `b7f321e3d397b87ef4d9c3f27f3a8ca148e128cc`, 13 files. The migration target was read at `/data/projects/dicom-tools/frontend`, HEAD `a885d19aa224a0288bf822b5ae710c0948c71b15`, the HEAD the name list records, with a clean status. The target's vendored bundles were read at `/data/projects/dicom-tools/src/dicom_tools/viewer/static/vendor/`. Every mutation ran on copies under the reviewer scratch directory `review-F-306-p1/`. Nothing in the target and no tracked file in the worktree was written, and the index was not touched.
**Author / reviewer**: author is the F-306 implementer agent. Reviewer is an independent Claude Opus 5.5 subagent that wrote none of the code, the plan or the guide.
**Result**: 2 defects, 2 smells, 3 nitpicks

Known and accepted, not counted: the four `<!-- pending: ... -->` placeholders waiting on F-304 and the operator's F-301 AC24 run. Each is marked twice, an HTML comment naming the owner and AC and a bold visible "Pending" paragraph, so none can be mistaken for content. Whether anything refuses them at release is S1 below.

## Commands run

| Command | Tree | Result |
|---------|------|--------|
| `python3 scripts/guide_census.py` | staged tree, `dist` built 18:02 | exit 0, 31 names, 31 rows, 59 checked names, 0 anchors |
| `python3 scripts/guide_census.py --target /data/projects/dicom-tools/frontend` | same, target at `a885d19a` | exit 0, 146 non-test sources |
| `python3 -B -m unittest scripts/tests/test_guide_census.py` | same | 23 OK |
| `python3 scripts/prose_check.py` | same | exit 0 |
| `npx eslint scripts/guide_census_ts.mjs` | same | exit 0 |
| `python3 scripts/guard_census.py` and `--check-runbook`, `.venv/bin` on PATH | same | exit 0, 0 watched by nothing, runbook matches its render |
| `bin/ocelli.sh gate packages` | same | exit 0, ALL GREEN, the census line printed after `package_check.py` |

## The census goes red for the right reason

Each mutation was on a scratch copy, passed through `--guide`, `--names`, `--declarations` or `--target`.

| Mutation | Result |
|----------|--------|
| C20 dropped from the list | exit 1, `C20: a call-map row with no entry in the name list` |
| a C22 `cornerstone.getEnabledElement` entry added to the list | exit 1, `C22 ...: no row in the call map` |
| V4's row duplicated | exit 1, `2 rows in the call map, not one` |
| V3's Ocelli cell emptied | exit 1, `the Ocelli cell is empty` |
| F2's Ocelli cell without "nothing", and a bare `nothing` | exit 1 both, `does not say nothing with a reason` |
| `dist`: `StackView.fitScale` renamed, `INCUMBENT_PET_WINDOW` dropped from `index.d.ts` | exit 1, C16, C18, V1 name the member and F1 the export |
| target copy: `c.getEnabledElement?.(node)` added in `StackViewport.tsx` | exit 1, `the target uses Cornerstone.getEnabledElement (viewer/StackViewport.tsx:169)` |
| target copy: `petWindow`'s `getPixelData` read removed | exit 1, `F1 CsImage.getPixelData: listed as accessed, the target only declares it` |
| `guide_census.py` copy: `len(found) > 1` to `> 2`, and the `declared` evidence branch disabled | `test_a_duplicated_row_is_refused` and `test_a_declared_only_name_now_read_is_refused` go red |

Two cases the author did not test, and both pass when they should not. They are S2 and N2.

## Mappings checked against both codebases

Every target `file:line` the call map and the behaviour sections cite was printed at `a885d19a` and matches: `StackViewport.tsx:61, 72-75, 167, 175, 182, 196, 228, 234, 235, 246, 247, 273-274, 281, 287, 303, 367, 415, 422, 429, 602, 616, 619, 631, 632, 633, 637-643, 658-667`, `DicomViewport.tsx:51, 59, 80, 81`, `cornerstone.ts:10, 12-16, 34-55, 118-126, 139-195, 214-219`, `session/clear.ts:29-39, 64-85`, `api/client.ts:91`. The Ocelli side, read in `packages/core/src` and the Rust sources:

1. **Zoom clamp.** `clampScale` is `max(min(0.05, f/20), min(max(20, f*32), s))`. Divided by `f` the bounds are `min(0.05/f, 1/20)` and `max(20/f, 32)`, and they reduce to `1/20 .. 32` exactly when `0.625 <= f <= 1`. The guide states this correctly, and more carefully than the plan, which said the clamp simply "becomes" `1/20 .. 32`. `fitScale()` is "CSS pixels per image column at zoom 1" (`stack-view.ts:167`), so `zoom = scale / fitScale()` holds.
2. **VOI arithmetic.** `(d=e,m=t,function(e){return 255*((e-m)/d+.5)})` is in `cornerstone-2.6.1.min.js`, character for character. HLD 18.3's 127.819 against 127.500 is quoted with its source.
3. **Default window.** `A.windowWidth=C-L,A.windowCenter=(C+L)/2` with `C=A.maxPixelValue*A.slope+A.intercept` is in the loader bundle. `DefaultWindowRule` (`stack-workers.ts:66-72`) is `"auto" | "range"` as the guide says.
4. **Colour identity.** `255*((x-127.5)/255+0.5) = x` is algebraically right, `COLOUR_VOI` is at `:616`, and the drag guard at `:415`. AC6 holds.
5. **PET.** `INCUMBENT_PET_WINDOW` is `{ upper: 0.995, sampleTarget: 200_000, minCount: 10 }` (`stack-workers.ts:96-100`). `positive_percentile_window` (`crates/ocelli-pixel/src/percentile_window.rs`) reproduces `petWindow`: step `max(1, floor(n / target))`, keep `v > 0` and finite, at least `minCount`, index `min(n-1, floor(n * upper))`, width the selected value, centre half of it. The table's rows are `PERCENTILE_RAMP_BYTES` and `INCUMBENT_PERCENTILE_BYTES` at `remote_display.rs:618-624`, and the display values recompute by hand, `(0.5 - 3.25)/6.5 + 0.5 = 0.0769`, times 255 is 19.615.
6. **VOI LUT bytes.** `[0, 1024, 2048, 4095]` to `0, 4, 8, 16` against `0, 64, 128, 255` is at `remote_display.rs:495-506`. The incumbent's shift `a.lut[...]>>o` is in the core bundle.
7. **Session clear against destroy.** `destroy()` (`stack-view.ts:1395-1418`) is idempotent and calls `canvas?.remove()` synchronously, so the target's own `onClear(disable)` followed by the effect cleanup's second `disable` is safe. `clearBrowserState` runs the resets in a `try` each, then `forgetStudy`, then `blankCanvases`, whose `c.width = 0` is outside its `try`, as the guide says. The quoted Chromium message is the one `packages/core/browser/stack.mjs:1258-1260` prints for F-301 AC20, and the F-301 review passes record `--session-clear` green. The guide's switch from the plan's `view.clear()` to `view.destroy()` in the reset hook is right: the target's hook is `disable`, and `destroy` is its replacement.
8. **Error mapping.** `ShowResult`'s refused arm carries `code: string` only (`stack-view.ts:109-112`), and `runShow` passes `first.fetched.refusal.code` (`:1033`), dropping `FetchRefusal`'s `status` (`stack-workers.ts:121`). The guide says so.
9. **C8, C9, C14.** `StackDecodePool.releaseBodies` aborts every fetch in flight and `close` terminates the decode workers (`stack-workers.ts:158-172`). `StackView.releaseFrame` also releases every index with the same frame of the same file (`:181` doc). `setFrameBudget(wasm, bytes)` and `releaseFrame(wasm, key)` exist at `frame-cache.ts:106` and `:167`.
10. **C6 and C5 defaults.** `decodeWorkers` defaults to `min(navigator.hardwareConcurrency || 1, 4)` (`stack-workers.ts:146`), against the target's `|| 2`, and the guide prints each correctly. `DEFAULT_FRAME_BUDGET_BYTES` is 134,217,728, the guide's 128 MiB.
11. **C18.** `defaultWindow()` returns `facts.window`, which includes the `range`, `auto` and `percentile` windows and is null for colour (`stack-view.ts:1316-1320`), so it stands in for `withPetWindow(getDefaultViewportForImage(...))` as the row says.
12. **Events named in prose.** `viewport.resized` is dispatched after a refit (`stack-view.ts:1222`) and `voi-lut-active` as an `error` event (`:657`, `:572`).
13. **Image space.** `imageToElement`'s doc (`stack-view.ts:383-384`) puts pixel `(i, j)`'s centre at `(i + 0.5, j + 0.5)`, as the overlay section says.

## The 401 question

The target never branches on HTTP status for a viewport load. `StackViewport.tsx`'s load `.catch` (`:252`) sets `failed` and reports the slice as not displayed, the prefetch at `:367` swallows every failure, and `DicomViewport.tsx:82` sets `failed`. None reads a status. Every `=== 401` in non-test source is on an `ApiError` from `api/client.ts`: `client.ts:91` itself, `pages/DocumentsPage.tsx:138` and `auth/LoginPlate.tsx:31`, none on an image fetch. Image requests go through the WADO loader's own XHR in its workers today, so a 401 on an image already reaches the app only as a failed load. Losing the status in `ShowResult` changes nothing the target relies on, and it is not a migration blocker. The guide's paragraph states this correctly. The `.dcm` endpoint also answers `Cache-Control: no-store` (`src/dicom_tools/viewer/app.py:1292-1297`), which bears on D2.

## The guard catalogue entry and the budget digest

Both changes were necessary. `guard_census.py` claims every refusal site of every scanned `.py`, and with the census sweep recorded complete it refuses a non-zero "watched by nothing" bucket, so a new `scripts/guide_census.py` with 30 refusal sites needs an entry. The entry carries two level-1 probes whose inputs come from AC1 and AC2, each with a control, and `covered_by` names the unit suite the `packages` gate runs. `ci/guard-probe-budget.json` changes in exactly two places: `entry_sites.guide-census: 30`, the count the census prints, and the `scripts/prose_check.py:INCLUDE_PREFIXES` digest, which is the declared constant the plan's own `docs/guides/` scope line changes. `--record` is allowed for an approved plan's change to a guarded value. The runbook diff is a re-render: `--check-runbook` agrees, and apart from renumbering it adds the two probe rows and one limit paragraph. F-310 also edits the runbook, and since the table is generated, re-rendering after the merge rather than hand-merging 499 lines is the right recovery. That the plan's write list omits the three files is N3.

## Findings

### D1. Defect. The LUT section says "two differences" and F-300 records five

**Where**: `docs/guides/legacy-cornerstone.md:283-299`.
**Trigger**: a port of a file with a Modality LUT Sequence, of an XA or Enhanced XRF file with one, or of a frame with a fractional modality value through a VOI LUT.
**Expected**: the guide lists every recorded way Ocelli's LUT handling departs from the loader's. F-300's approved plan, item 7 (`.claude/plans/F-300-design.md:96`), names three that Ocelli does not copy and ends "The migration guide, F-306, lists all three": (a) the incumbent indexes the Modality LUT without subtracting the first mapped value, (b) it rounds a fractional value with `Math.round` before a VOI LUT lookup where Ocelli takes the entry at or below, (c) with a Modality LUT and no window pair its range window is over stored extremes with slope 1, where Ocelli's is over the LUT's output. F-306's own plan, scope part 3, also asks for "the XA and XRF exclusion": the loader applies the Modality LUT only when `me(sopClassUID)` holds, which is false for `1.2.840.10008.5.1.4.1.1.12.1` and `1.2.840.10008.5.1.4.1.1.12.2.1` (read in `cornerstoneWADOImageLoader.min.js`), and no SOP class test exists in `crates/ocelli-dicom/src/frame_presentation.rs` or on the remote route.
**Actual**: "Both are applied as the loader applies them, with two differences", the VOI LUT bytes and the refused drag. The statement is false on four counts. Difference (c) also qualifies the default-window section's "For a positive slope it equals the incumbent's window" (`:158`), which holds only without a Modality LUT.
**Contract violated**: F-300 plan item 7, F-306 plan scope part 3 and AC5, D14's "claim measured divergence".
**Smallest regression**: none is mechanical. The reviewer checks that the section names (a), (b), (c) and the XA and XRF policy, each with the bundle expression and Ocelli's rule.

### D2. Defect. The guide says the `_cb` token stays in `url`, and its own code drops it

**Where**: `docs/guides/legacy-cornerstone.md:97` (C12), `:324-331` (`entryFor`), `:349-351`.
**Trigger**: a port that follows the C12 row by pasting `entryFor`.
**Expected**: C12 says "The `_cb` token stays part of `url`", and the purge section says the token "stays part of each entry's `url`". The token is not in the app's URLs. `imageIdFor` (`cornerstone.ts:218`) adds `_cb=${cacheToken}` to `file`. So either `entryFor` adds the token, `{ url: file + sep + "_cb=" + token, frame }`, or the guide says the token is dropped and Reload's refetch is left to `StackFetchOptions.cache` or the server's headers.
**Actual**: `entryFor` returns `url.slice(0, frame.index)` or `url`, with no token, and the text says the token stays. The prose and the code contradict each other, and "the same three lines `imageIdFor` uses" are two of its three. The practical effect today is small because the target's `.dcm` endpoint sends `Cache-Control: no-store`, but that is a property of the server the guide does not mention.
**Contract violated**: AC8 maps the image ID faithfully. Microscope severity rule, a claim in prose that is false.
**Smallest regression**: add the token in `entryFor`, or reword both sentences. A reviewer's check: the code block's output for `/a.dcm?frame=3` against what C12 says `url` holds.

### S1. Smell. Nothing refuses a guide still carrying a placeholder or no anchors

**Where**: `scripts/guide_census.py:52`, `:173-184`, `:303-307`.
**Trigger**: F-304 lands, and the guide is released or the story is completed without the four blocks being filled.
**Expected**: the lead's condition for accepting the placeholders is that the census refuses the guide if one is left unfilled at release, and AC4 says every anchor the guide cites resolves in F-304's template.
**Actual**: with all four placeholders in place the census exits 0 and only appends "the worked example is pending F-304". `PENDING` is `<!-- pending: F-304`, so the F-301 AC24 block is not even noticed. `anchor_problems` passes with zero anchors whether or not `main.tsx` exists, so once F-304's template is on disk a guide with no `example-anchor` at all still passes AC4. No release or close-sprint script reads `docs/guides/` (grep over `scripts/`, `.claude/commands/` and `docs/RELEASE.md`). The npm README links to this file on `main`, so an unfilled "Pending F-304" paragraph would ship to users.
**Contract violated**: AC4, and the stated condition for accepting the placeholders.
**Smallest regression**: refuse any `<!-- pending:` once the example file exists, or under a `--release` flag the release path runs, and refuse zero anchors when `EXAMPLE` exists. A unit test with `main.tsx` present and the guide unchanged must go red.

### S2. Smell. The Ocelli cell is not tied to its checked names

**Where**: `scripts/guide_census.py:150-170`, with the guide's claim at `docs/guides/legacy-cornerstone.md:27-28`.
**Trigger**: in a scratch copy, C15's Ocelli cell changed to `view.display(index)` and `view.setViewport(display)`, neither of which exists, with the checked column left as `StackView.show`, `StackView.setDisplay`.
**Expected**: refused. The guide says the census "refuses an Ocelli name the built ... declarations do not export", and AC2 says "every Ocelli name in the call map is exported".
**Actual**: exit 0. Only the hand-written fourth column is closed against `dist`. Today every `view.x`, `pool.x` and bare export in the Ocelli cells is real (a scan of all 31 rows found only `pool.releaseBodies` in C10 and `view.facts.kind` in F4 outside their row's checked set, and both exist). The failure mode is the one AC2 names, a rename in review: the fixer updates whichever column went red and the other drifts silently.
**Contract violated**: AC2, and the guide's own description of the census.
**Smallest regression**: derive the checked set from the Ocelli cell's backticked `view.`, `pool.` and `display.` names, using the aliases the guide declares at `:79`, plus bare identifiers, or refuse a backticked name in the cell that is not in the checked column. The C15 mutation above is the test.

### N1. Nitpick. "The incumbent" is used about thirty times in public user documentation

CLAUDE.md asks that anything public treat cornerstone as a debt to acknowledge rather than a rivalry. The guide is factual and never disparaging, and it credits the cornerstone3D ramp. But "the incumbent" is this repository's internal term, it reads as a contest to an outside user, and the guide never says that cornerstone-core is the behaviour the port is compared against. Prefer "cornerstone-core" or "the loader", and add one sentence acknowledging that the port's reference is cornerstone-core's own output.

### N2. Nitpick. `--target` misses an access through `any`

A target copy with `(window as any).cornerstone.getEnabledElement(node)` passes `--target` at exit 0, because the helper only follows values typed by the five aliases. The helper's header states that scope, but the guide's `:29-30`, "refuses a name the source uses that the list lacks", does not qualify it. A new vendor global or a new alias in the wrapper is missed the same way. One clause in the guide would make the claim exact.

### N3. Nitpick. Three files outside the plan's write list

`scripts/guards/catalogue.py`, `ci/guard-probe-budget.json` and `docs/runbooks/guard-verification.md` are not in the plan's "Writes". Each is a forced consequence of a listed write (a new refusing script, and `prose_check.py`'s scope), so this is bookkeeping. The F-306 completion record should name them so the F-310 merge expects the runbook conflict. Also, the default-window section cites "its AC1 fixture" for the negative-slope case, which is AC2 in `crates/ocelli-pixel/tests/range_window.rs:124-130`.

## Not exercised

- AC4, AC7's F-304 half, AC8's F-304 half and AC9's cine figure. Pending by agreement.
- The `--target` run at any target HEAD other than `a885d19a`.
- The visual result of any mapping. Nothing was drawn, the guide implements no arithmetic, and every number was checked against the fixture or bundle that owns it.
