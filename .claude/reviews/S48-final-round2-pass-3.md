# S48 final round 2 review, pass 3

**Reviewed**: canonical tree `/Users/atulsharma/Documents/projects/tensorbee/ocelli`, branch `sprint/s48` at HEAD `57008d7d`, plus the uncommitted diff over 24 files, `git diff | shasum -a 256` `cf2b3de1d285267e7c90a200f05247f793155183cc3374a1a6b8e0fa6fc46bd4` before the pass and again at its end. The round 1 to round 2 delta was isolated against the coordinator's `scratchpad/round1.diff`, whose `shasum` is `150ccc71...`, the tree pass 2 reviewed.
**Author / reviewer**: the diff was written by GLM under the coordinator. This pass is by a Claude microscope subagent that wrote none of the diff, none of the pass 1 records and not pass 2.
**Result**: 0 defects, 2 smells, 2 nitpicks

## Scope

The whole uncommitted diff, with weight on round 2's delta: the pass 2 closures, the never-reviewed F-250 S2 remote-sheet case in `compare.mjs`, the implementer's question on the D1 refusal's control point half, the F-277 wording, and every other new factual sentence round 2 added.

## Closures of pass 2

| Pass 2 finding | Status | Evidence |
|---|---|---|
| D1, README MONOCHROME2 | Closed | `README.md:333` to `:335` now says the folder viewer does not display it and the page refuses the one-channel reply, matching `page.html:7132` to `:7135`. The later `@ocelli/core` sentences at `:339` to `:344` are about the library, unchanged and outside this claim |
| D2, decode permit | Closed | `build-targets.md:94` to `:96` says "one of the two decode workers", matching `schedule.rs` `WORKERS = 2` |
| D3, livewire comparison | Closed | `feature-availability.md:217` to `:221` now says the P1-AC4 node comparison was run and recorded in `geometry.md` and the queue and snap divergence stays named. `F-263-design.md:1837` to `:1840` carries the correction and its citation, `F-263-phase1-independent-pass-3.md` line 53 ("The row is no longer open"), checked |
| D4, decimation condition | Closed | `public-api.md:437` to `:438` against `waveform.ts:1051`, `insideEnd - insideFirst > 2 * deviceWidth` |
| S1, edge half untested | Closed | New case `page-spline.test.ts:111` to `:125`. Mutation M1 below turns it red and only it |
| S2, AC26 owner | Partly closed, see S1 of this pass | F-288 filed in `BACKLOG.md:456` and `allocation.json`, cited at `F-265-design.md:2277`. The row is unscheduled while the plan says carried to S49 |
| N1, bidirectional condition | Closed | `feature-availability.md:215` to `:217` against the remark at `page.html:11157` |
| N2, "zero or more than one" | Closed | `dicom-ingest.md`, the limits paragraph |
| N3, "waits for F-202" | Closed | `grep -rn "waits for F-202\|until F-202" docs/lld README.md examples/folder-viewer/src/*.html` returns nothing. `feature-availability.md:33`, `overlays.md:66`, `build-targets.md` mask paragraph all reworded |
| N4, prose semicolon | Closed | `more.html:155` now two sentences |
| N5, README wrap | Closed | `README.md:694` to `:697` |

## Acceptance challenged

- F-250 AC9, composed with F-249's sheet: the sheet opened on the remote-owned cell itself. Two independent wrong behaviours were injected into `compareSelectionChanged` and both are rejected by the new case alone, the earlier remote case at `compare.mjs:938` to `:942` staying green under each.
- F-250 AC11's 410 retry as the reason for the case's two requests. Plan `F-250-design.md:366` ("On410 re-ensure both selected files once"), `:637` and `:650` to `:651` ("For410, invalidate both held ids and re-ensure both exactly once") match `fetchCompare` at `page.html:12155` (first send) and `:12167` (the one retry), both line numbers exact. The same mechanism is what the local suite's AC1 case asserts at `compare.mjs:493` to `:499`, the folder open's held ids retired by `take_encoded_if_ready` after decode. The observed run total, `remote: 4 compare requests`, is 2 for this pick plus the held reply and its recompare in the next case. That a.dcm, rather than b.dcm or both, is the side that retired was not instrumented. The count is 2 in every one of those cases, so the assertion does not depend on it.
- F-263 D1 refusal, the implementer's question, decided below as N1.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|---|---|---|---|
| `npx vitest run examples/folder-viewer/src` | tree at `cf2b3de1` | now | 0, 8 files, 538 passed |
| M1: edge loop body to `onPolygon = false && ...` (`page.html:9585`) | edited, reverted by edit | now | 1 failed, "still refuses an add on the polygon edge of a ring-less spline away from its control points", 9 passed |
| M2: control point half to `let onPolygon = false;` (`page.html:9581`) | edited, reverted by edit | now | 10 passed, green |
| `node examples/folder-viewer/tests/browser/compare.mjs`, unmodified | release viewer built by the suite's `ensureViewerBinary("release", true)`, which runs `cargo build --release`, `page.html` reaching the binary through `include_str!` at `serve.rs:50` | now, before and after the mutations | 0 both times, `remote: 4 compare requests` |
| M3: remote refusal skipped when `remoteOwns(viewports[activeCell])` (`page.html:12102`) | edited, rebuilt by the suite, reverted | now | 1, `waitStatus` throws at `compare.mjs:961`, status "The comparison could not be read." where the remote refusal was expected. The earlier case at `:938` passed first |
| M4: refusal kept but a `/metadata/compare` POST sent when the active cell is remote-owned | edited, rebuilt, reverted | now | 1, "AC9: the sheet over the remote-owned cell sent a compare request for a remote frame" and "sent 3 compare requests, not the 410 retry's two". The earlier case at `:941` stayed clean |
| `python3 scripts/backlog_check.py` | tree at `cf2b3de1` | now | 0, 311 F-IDs |
| `python3 scripts/prose_check.py` | same | now | 0, clean over 1960 files |
| `ls` of `/private/tmp/ocelli-s48-f277`, `ocelli-s48-f277-codex`, `S48-F277-prototype-before-baseline` | filesystem | now | all three absent, no `/private/tmp` entry matches ocelli, 277 or proto |
| `git cat-file -t 603fae2e...`, `git fsck --unreachable --no-reflogs` | object database | now | `tree`, listed as unreachable. `git diff --stat fca82d81 603fae2e` gives five files, 1304 insertions, `tools/bench` runner and test for `viewer_auto_window_peak` |
| `git diff | shasum -a 256` after every revert | tree | now | `cf2b3de1...` each time |

## Defects

None.

## Smells

### S1, AC26 is carried to S49 by an owner row that no sprint holds

**Where**: `.claude/plans/F-265-design.md:2276` to `:2278` against `docs/sprints/BACKLOG.md:68` and `:456` and the F-288 entry in `docs/sprints/allocation.json` (`"sprint": ""`).
**What**: the plan says AC26's measured comparison "is carried to S49, owned by F-288". The ledgers file F-288 with sprint `-`, and `BACKLOG.md:68` names it "an unscheduled Phase 1 comparison follow-up". `allocation.json` holds nine `"sprint": "S49"` stories and F-288 is not one of them. The F-287 row's note records S49 as an agreed allocation that unscheduled filings do not change.
**Trigger**: S49 intake reading the sprint column, or `grep '| S49 |' docs/sprints/BACKLOG.md`, which does not list F-288.
**Expected vs actual**: a comparison carried to S49 has its owner scheduled in S49, or the plan says it is carried to an unscheduled follow-up. Actually the plan and the ledgers disagree, so pass 2 S2's mechanism, nothing schedules the comparison and the More row's "pending" stands indefinitely, survives the new row. The operator's ruling itself was not seen by this pass and is not in question.
**Smallest fix**: one of two, operator's choice. Schedule F-288 in S49 in both `BACKLOG.md:456` and `allocation.json`, which changes S49's allocation, or reword the plan to "carried to the unscheduled follow-up F-288".

### S2, the F-277 carry tells S49 to restart code that survives only as an unreachable git object

**Where**: `docs/sprints/CURRENT_SPRINT.md`, the F-277 carried bullet, and `.claude/plans/F-277-design.md:1612` to `:1614`.
**What**: "the prototype directory its progress note names under /private/tmp no longer exists, so S49 starts F-277's code again from its plan." The absence is true. The consequence overlooks the instrument the same progress note records, `.claude/scratch/F-277-progress.md:5`: "stagedinstrument603fae2e...", "Fiveinstrumentfiles byte-identical to independentpass4". That tree exists in the object database and is unreachable. `git diff --stat fca82d81 603fae2e` shows the five `tools/bench` files, 1304 lines. Neither `work/f-277-codex` nor `work/f-277-glm` holds it, both sit at base commits with no F-277 commit.
**Failure mechanism**: the next `git gc` past the prune expiry deletes the only copy of an instrument that passed four independent review passes, and the ledger meanwhile directs S49 to rewrite it from the plan, repeating that review loop. Secondary, the progress note does not name the prototype directory under `/private/tmp`. It names the worker worktree, and the prototype archive path `/private/tmp/S48-F277-prototype-before-baseline` is in `.claude/scratch/S48-run.json:1139` and `F-277-instrument-codex-pass-2.md:34`.
**Smallest fix**: the coordinator or operator pins the tree on a ref, for example a commit from `git commit-tree 603fae2e -p fca82d81` on a `work/f-277-instrument` branch, and both sentences become "The product prototype at /private/tmp/S48-F277-prototype-before-baseline no longer exists, so S49 restarts the product code from its plan. The instrument, staged tree 603fae2e and byte-identical to its independent pass 4, is kept on work/f-277-instrument." If the operator prefers to discard it, say so in the sentence instead.

## Nitpicks

- N1, the implementer's question. In `page.html:9581` the `nearestControlPointIndex` half of the D1 refusal is subsumed by the edge loop at `:9582` to `:9586`. Every control point is an end of two edges of the closed polygon and `squaredDistanceToSegment` at `t = 0` is the Euclidean distance to that end, which is the metric `marks.ts:180` uses. M2 confirms no test can tell. The only inputs where they differ are a non-finite neighbour on both sides of a finite control point, and spline points only come from `imagePoint` (finite and clamped to the image) and reload as freeform marks, so it is unreachable. It is not a guard that never runs, it changes no behaviour, and no edit to it can cause a wrong outcome, so it does not meet the smell bar. Smallest tidy-up if wanted: `let onPolygon = false;` and comment "within the distance of an edge of the closed control polygon, whose ends are the control points".
- N2, the comment at `compare.mjs:966` to `:971` attributes the first 410 to a.dcm. b.dcm's prefetch decode, which the local case's comment at `:493` relies on, may retire it as well. The count is two either way. Optionally "at least one side's encoded bytes were retired after decode".

## Verified clean

- Every pass 2 trigger replayed, table above.
- The new F-250 S2 remote-sheet case: its premise (A unset, both pickers list the local files and the remote frame, remote rows paint), its refusal check and its request count each observed in a green run and each made red by a mutation that leaves the earlier remote case green, M3 and M4. The `closeModal` global added to the eslint header is used at `:949`.
- The 2-request reasoning: the two `sendCompare` call sites and the plan's three cited lines, exact.
- The new spline edge test discriminates the edge half, M1.
- `F-263-design.md` correction's citation, line 53 of the independent pass 3 record.
- F-288 rows: unique F-ID and E-ID, `depends_eids` E38.60 is F-265's, placed in the M21 section consistent with F-285, `backlog_check.py` clean.
- README, `use.html` and `more.html`: round 2 changed only `README.md` (MONOCHROME2, chord rewrap) and `more.html:155` (semicolon). "A chord press on the spline itself away from a control point does nothing" holds for the Ctrl or Cmd delete chord, `splineGesture`'s `index < 0` continue, and the Shift add on a ring-less spline's polygon is the D1 refusal, which the README does not contradict.
- The round 1 to round 2 delta contains no other new factual sentence. Prose and backlog checks clean.

## Limitations and handoff

- Not run: cargo tests, any other viewer-browser suite, `launcher.mjs`. The coordinator's round 1 receipts stand for those, and round 2 touched no Rust or page code.
- The ruling quoted in `F-265-design.md:2276` and the F-277 operator closure were not seen by this pass.
- Logs of the four compare runs are in the session scratchpad under `rev-p3/`.
- Next owner: the coordinator, with the operator for S1's choice and S2's preservation decision. A fresh pass reviews that repair. This is a bounded review of the uncommitted diff and does not establish sprint readiness.
