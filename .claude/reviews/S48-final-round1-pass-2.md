# S48 final round 1 review, pass 2

**Reviewed**: worktree `/private/tmp/ocelli-s48-rev2`, detached at `57008d7d89bcc914c6d1b647aceed8891f604530` (index tree `328e0879283d383f75e69a6b270a21cd7bed6d49`, equal to HEAD), plus the unstaged diff over 19 files, `git diff | shasum` `150ccc7158e8857748a723472eddbf6a9edb704a`. `examples/folder-viewer/tests/browser/compare.mjs` is excluded by the coordinator (F-250 S2's browser case, being reworked elsewhere) and was neither reviewed nor run.
**Author / reviewer**: the diff was written by GLM. This pass is by a Claude microscope subagent that wrote none of the diff and none of the pass 1 records. Pass 1 records were read from the canonical tree's untracked `.claude/reviews/*-final-tree-pass-1.md`, since the review worktree does not hold them.
**Result**: 4 defects, 2 smells, 5 nitpicks

## Scope

Bounded to the uncommitted diff. Pass 1 closures replayed: F-263 D1 and D2, F-250 S1, F-280 D1, F-265 S1. Documentation truth fixes and every new factual sentence in the nine LLD files, `README.md`, `use.html`, `more.html`, `render-worker.js` and `docs/sprints/CURRENT_SPRINT.md` were checked against code. No cargo, no browser suite, per the brief.

## Closures

| Pass 1 finding | Status | Evidence |
|---|---|---|
| F-263 D1, ring-less spline refuses later adds | Closed in code. Test coverage partial, see S1 | Replay with the real Euclidean `nearestControlPointIndex` over the actual `splineGesture`: bowtie Catmull-Rom with `result: null` listed first, Shift click on the later valid ring, status `""`, valid spline 4 to 5 points. Adjacent: click on the bowtie's crossing edge (50,50) refuses by name. Off-mark click: status `""`, where pass 1 showed the refusal |
| F-263 D2, Cardinal follows live Scale | Closed | `splineTypeToken` returns `note.splineType` first. Mutation M4 (restore the old first line) turns "keeps a note's stored Cardinal token" red. The only other caller, placement at `page.html:9351`, passes `null` and still reads the input |
| F-250 S1, `compare_json` no-log contract | Closed | `compare.rs:111` to `:112` on the public function re-exported by `lib.rs:39` |
| F-280 D1, remote window exception | Closed | `more.html:192` and `viewport.md:160` to `:163` now carry it. Replayed against code: `remoteFactsRelay` ends in `remoteInitialPresentation(pair, owner)` at `page.html:3070`, which calls `remoteReplayView(..., remoteWindowFromFacts(owner.facts))` at `:3535` |
| F-265 S1, AC26 carried | Closed as worded, mechanism partly open, see S2 | `F-265-design.md:2276` to `:2278`. The More row at `more.html:162` does say "pending" |

## Acceptance challenged

- F-263 P1-AC13 with D4's per-target refusal rule, through a discriminating case pass 1 did not have: the real page's core is Euclidean (`packages/core/src/marks.ts:180`), the vitest double is Chebyshev, so I replayed with the real metric and with the edge loop removed (below).
- MONOCHROME2 MPEG-2 in the folder viewer: `page.html:7132` to `:7135` throws "The video preview grid did not match its source." for any video reply whose `X-Ocelli-Channels` is not 3, so no documentation may say the folder viewer draws such a file.
- Feature availability on tier C for the remote route: `render-worker.js:9` draws through the CPU raster on every tier, which supports `feature-availability.md:200`.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|---|---|---|---|
| `npx vitest run examples/folder-viewer/src/page-spline.test.ts` | worktree diff above | now | 0, 9 passed |
| M1: delete `if (!onPolygon) continue;` | `page.html` copy restored by `cp`, sha1 `4cae9417...` before and after | now | 1 failed, the new D1 add case, red for its reason |
| M2: edge loop body to `onPolygon = false` | same | now | 9 passed, stays green |
| M3: control point half to `let onPolygon = false` | same | now | 9 passed, stays green |
| M4: revert the D2 first line | same | now | 1 failed, the stored-token case |
| M5: `if (!onPolygon) continue` to `if (false) continue` | same | now | 1 failed, the D1 add case |
| Node replay of `splineGesture` with Euclidean core, scratch `replay.cjs` | unmodified `page.html` and an M2 copy in scratch | now | unmodified: trigger `""` and 5 points, crossing edge refuses, off-mark `""`. M2: crossing edge `""`, the refusal is lost |
| `python3 scripts/prose_check.py` | worktree | now | 0, clean over 1960 files |
| `bin/ocelli.sh test ocelli-folder-viewer`, viewer-browser up to compare.mjs | canonical tree, same diff | coordinator receipt, not rerun | green, corners.mjs rerun once after a load timeout |

## Defects

### D1, README still says the folder viewer draws a MONOCHROME2 MPEG-2 file

**Where**: `README.md:333` to `:335`, in the folder viewer paragraph that begins at `:310`.
**What**: "A MONOCHROME2 MPEG-2 file draws its Y plane through the monochrome chain and says its chroma was not drawn." The diff corrected the same sentence in `use.html:294` and `more.html:184`, but not here.
**Trigger**: open a MONOCHROME2 MPEG-2 file such as corpus row `video_mpeg2_es_mono2.dcm` in the folder viewer.
**Expected vs actual**: the README says the Y plane draws. The page refuses at `page.html:7132` to `:7135` because the reply's channel count is 1, and the cell shows "The video preview grid did not match its source.", as the corrected `use.html` sentence and the new F-242 bullet in `CURRENT_SPRINT.md` say.
**Why it is wrong**: microscope section 3, README is always in scope and a false behaviour sentence there is a defect.
**Smallest fix**: replace the sentence with the `more.html` wording, "A MONOCHROME2 MPEG-2 file does not yet display in the folder viewer, the page refuses its one-channel reply." No test change.

### D2, build-targets says the waveform route waits on a one-decode-at-a-time permit

**Where**: `docs/lld/build-targets.md:94` to `:95`, new in this diff.
**What**: "a waveform body waits on the same one-decode-at-a-time permit".
**Trigger**: read `examples/folder-viewer/src/schedule.rs:1` ("Two long-lived decode workers"), `:24` (`const WORKERS: usize = 2`) and `acquire_decode` at `:165` to `:169` ("either decode thread takes the job").
**Expected vs actual**: the scheduler grants a decode slot on either of two workers, so two decodes run at once. The sentence says one at a time. The other half, the same `busy_reply` 503 (`serve.rs:1378`) and the same `acquire_decode` call as the preview route, is true.
**Smallest fix**: "waits on the same decode scheduler slot as a preview, one of the two decode workers, and a busy server answers the same 503". No test change.

### D3, feature-availability says the livewire comparison is unrun and the snap divergence measured

**Where**: `docs/lld/feature-availability.md:217` to `:219`, new in this diff.
**What**: "with the snapped-anchor divergence measured and named, and the reference comparison row for the livewire path stayed unrun in phase 1."
**Trigger**: compare with `docs/lld/geometry.md:232` to `:242`, which says the P1-AC4 node comparison "has been run against the pinned 5.8.2 `LivewireScissors`", gives the step-edge cost 2.553333282470703 against 2.5533333333333332, and says "The queue and snap divergence itself stays named ... not a measurement". `.claude/reviews/F-263-phase1-independent-pass-3.md:53` reproduced that run independently and records "The row is no longer open."
**Expected vs actual**: both halves of the new sentence are the opposite of the geometry LLD and the independent receipt. The plan's own close-out paragraph (`F-263-design.md:1836`) still says "unrun", which is where the stale wording came from.
**Smallest fix**: "The livewire cost follows the reference's rules. The P1-AC4 node comparison against the pinned LivewireScissors was run and recorded in `geometry.md`, and the queue and snapped-anchor divergence stays named, D14, not measured." Optionally correct `F-263-design.md:1836` in the same edit so the plan stops seeding the error.

### D4, public-api states the decimation condition reversed

**Where**: `docs/lld/public-api.md:437` to `:438`, new in this diff.
**What**: `drawWaveform` decimates "through `columnExtremes` when the column is narrower than the sample pitch".
**Trigger**: `packages/core/src/waveform.ts:1051`, `lane.decimate = lane.insideEnd - lane.insideFirst > 2 * deviceWidth`, used at `:1156` to `:1173`.
**Expected vs actual**: the code decimates when the visible samples exceed twice the device width, that is when a device column spans more than two samples, so the column is wider than the sample pitch. The sentence says the reverse, which describes the case that walks full resolution.
**Smallest fix**: "decimating device columns through `columnExtremes` when the visible samples exceed twice the device width".

## Smells

### S1, the edge half of the D1 refusal predicate has no discriminating test

**Where**: `examples/folder-viewer/src/page.html:9581` to `:9586` against `examples/folder-viewer/src/page-spline.test.ts:97` to `:109`.
**What**: the refusal case clicks (20,0), a control point of the ring-less spline, so either half of the predicate refuses it. Mutation M2 (edge loop never true) and M3 (control point half never true) each stay green. In the real page the core is Euclidean, so the control point half is subsumed by the edge half and the edge loop carries the whole predicate. The harness's Chebyshev `nearestIndex` hides that.
**Failure mechanism**: a later edit that drops or breaks the edge loop passes the suite, and a Shift click on a pending or failed spline's edge away from its control points then does nothing silently instead of naming the refusal. Reproduced with M2 and the Euclidean core: the click on the bowtie's crossing edge at (50,50) goes from the ring-not-arrived refusal to `""`.
**Smallest fix**: one case with a ring-less spline whose control points are far apart, for example (0,0), (100,0), (100,100), (0,100), Shift clicking (50,0) on an edge more than 6 from every control point, asserting `RING_NOT_ARRIVED` and unchanged points. Confirm it goes red under M2.

### S2, AC26's carried comparison names an owner no ledger holds

**Where**: `.claude/plans/F-265-design.md:2276` to `:2278`.
**What**: the new sentence carries AC26 to S49 "owned by this story's S49 follow-up". `docs/sprints/BACKLOG.md` has no such row (F-265 at `:453`, F-285 at `:454` is the first-draw benchmark), and the new carried bullets in `CURRENT_SPRINT.md` do not include F-265.
**Failure mechanism**: pass 1 S1's mechanism was "nothing schedules the comparison, since no backlog row names it". That is still true, so S49's intake has nothing to pick up and the "pending" sentence in `more.html:162` can stand indefinitely.
**Smallest fix**: file the S49 follow-up row naming AC26's measured cornerstone comparison and cite its F-ID here, or name an existing row. The operator's ruling itself is not in question.

## Nitpicks

- N1. `docs/lld/feature-availability.md:215` to `:217` gives "the bidirectional group's withheld ruling stands, so no group is written" without its condition, so it reads as never saving, against `more.html:155`'s "bidirectional ... save". Add "on an image whose patient spacing gate withholds the axes", as `page.html:11157` says.
- N2. `docs/lld/dicom-ingest.md:298` to `:299` says "exactly one item, and zero or more refuse". Write "zero or more than one", as `waveform.rs` `items.len() != 1` does.
- N3. Outside the diff, but contradicted by the diff's new `feature-availability.md:200`: `feature-availability.md:33`, `overlays.md:66` and `build-targets.md:1167` still say the remote mask route "waits for F-202". The S48 viewer review names the real blocker as F-247's own slice 6.
- N4. The edited F-263 row at `more.html:155` keeps its earlier prose semicolon (between "kinds save" and "the angle save"). `prose_check.py` does not flag it, and CLAUDE.md forbids it.
- N5. `README.md:694` to `:697` hard-wraps unevenly ("A chord press on the" then "searches" alone on a line).

## Verified clean

- `use.html:294` MONOCHROME2 sentence against `page.html:7132` to `:7135`, the message text exact.
- `more.html:184` MONOCHROME2 sentence, `:189` F-274, `:190` F-275 and `:192` F-280 rows, stale clauses removed. The F-274 "VOI function as a name" wording against `page.html:7075` and `:7158` (`X-Ocelli-Window-Function` carries `chosen.fn`), and the same fix at `README.md:410` to `:412`.
- `more.html:155` "the ETDRS grid and the drag probe are not saved".
- `README.md:694` to `:695` chord clause against `F-263-design.md` (every phase 1 browser run was on macOS).
- `render-worker.js:61` to `:65` against `:1016` to `:1031`, `:1277` to `:1278` and `probeAdapterOnce` at `:1800`. `page.html` has no `probeAdapter` sender.
- `feature-availability.md:200` to `:201` against `render-worker.js:9`. F-265 paragraph `:223` to `:229` against `render-worker.js` `drawWaveform` calls at `:872` and `:961`, the CI `viewer-browser` job at `ci.yml:495` and `:520`, and AC24's plan row.
- `build-targets.md:80` to `:84`: `waveform_staged` and `waveform_ptr` in `crates/ocelli-wasm/src/remote.rs:2053` to `:2062` under `#[cfg(feature = "decode-worker")]`, and `remote_waveform.rs` imports only `ocelli_dicom`. `:89` to `:99`: `POST /waveform` at `serve.rs:600`, the id-and-body 400 at `:1052`, the `waveform` entry in `LIBRARY_FILES` at `:923`, and `@ocelli/core` re-exporting `./waveform.js`.
- `dicom-ingest.md` metadata row walk: `MAX_HEADER_ROWS` 4096, `VALUE_CAP` 1024, `BULK_TEXT_CAP` 64, the five `RowKind` spellings, `RecordedPixel`, `PixelValueLengths`, the entry point names and the decode caller at `remote.rs:917`. Waveform reader: the 16 reviewed and 5 admitted classes, `WAVEFORM_MAX_SAMPLES` 4,194,304, the 15 codes `WaveformError::code` returns, both `waveform-class` routes, and the WFM1 writer's framing (`WFM1`, `u32` length, space padding to four, 65,536 bound, little-endian `f32`, optional `parseCount`).
- `public-api.md` waveform section other than D4: `WAVEFORM_MAX_SAMPLES`, the `parseWaveformRecord` refusal codes and the NaN padding-evidence rule (`waveform.ts:392` to `:404`), and the `defaultWaveformView` defaults and `waveform-skew` refusal at `:464` to `:488`. The F-249 demo sentence against the Headers sheet's VM column (`page.html:1114`) and the More row.
- `CURRENT_SPRINT.md` new bullets: F-242 depends on F-241 (`BACKLOG.md:388`). The video size record's 2,943,774 and 3,090,962 against `ci/wasm-video-size.json`. The 3,087,206 measurement matches `build-targets.md:1021` (not remeasured). `tests/remote_route.rs` and `OCELLI_TEST_ARMING` are absent and `pin_and_size_check.py` has no decode accept path or gzip ceiling. The unconditional remote mask notice at `page.html:3910` and `:7899`.
- The LLD contributor lines and dates are consistent with the stories in the diff.
- Added prose has no em-dash, and `prose_check.py` is clean.

## Limitations and handoff

- Not run: cargo, any browser suite, `compare.mjs`. The coordinator's receipts are the only evidence for the Rust and browser halves of this tree.
- Not verified: CURRENT_SPRINT's F-277 claim that "the prototype directory its progress note calls preserved holds no files". No F-277 progress note exists in either tree. The wording matches `F-277-design.md:1613`. The F-242 AC5, AC7, AC9 and AC14 details are taken from the S48 F-242 sprint review, not re-derived.
- Next owner: implementation fixes D1 to D4, S1 and S2 (S2 may need the operator to name the follow-up row), and then a fresh independent pass 3 reviews that repair. This is a bounded review of round 1's diff. It does not establish sprint readiness or any story's acceptance.
