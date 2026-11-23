# S48 completion metadata review, pass 1

**Reviewed**: canonical tree on branch `sprint/s48` at HEAD `57008d7d`, plus
the uncommitted diff. Scope is the completion metadata for F-248, F-249,
F-250, F-263 (phase 1), F-265, F-274, F-275, F-279 and F-280:
`docs/sprints/AS_BUILT.md` lines 6286 to 6503, the nine
`docs/sprints/SPRINT_TRACKER.md` rows, the `docs/sprints/BACKLOG.md` status
diff, the nine new `CHANGELOG.md` lines 729 to 737, and the
`docs/sprints/CURRENT_SPRINT.md` story table and carry reasons.
**Author / reviewer**: metadata written by the coordinator. Reviewer is an
independent Claude microscope agent that wrote none of the metadata, plans
or code.
**Result**: 8 defects, 2 smells, 3 nitpicks

## Acceptance challenged

- Every "Fixture provenance" field against the citations present in the
  fixture files, not against the plan's Tests table it was copied from.
- Every "LLD updated" field against the `**F-IDs that contributed:**` lines
  of `docs/lld/*.md`.
- Every "Notes for future sessions" field against the plan's open rows, the
  per-story final-tree records and `.claude/reviews/S48-sprint-review-viewer.md`.
- Measurement and observation claims against receipts: AC19 of F-248, AC24
  of F-265, the decode size record.
- The nine CHANGELOG lines against the behaviour the AS_BUILT entries and the
  More rows describe, including the F-280 remote exception.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|---|---|---|---|
| `python3 scripts/backlog_check.py` | working tree | now | 0. `OK: 311 F-IDs, 206 done` |
| `python3 scripts/prose_check.py` | working tree | now | 0. clean over 1960 files |
| `python3 scripts/gen_sprint_plan.py --check` | working tree | now | 0. 275 planned F-IDs agree |
| `python3 scripts/sprint_workflow.py status` | run state | now | nine stories `completed`, reviews column `-` for all nine |
| `python3 scripts/sprint_workflow.py close-preflight` | run state | now | FAIL, `F-248 ... F-280 has no recorded review pass`, `no sprint-scope review recorded` |
| `grep 'F-IDs that contributed.*F-NNN' docs/lld/*.md` per story | working tree | now | matches every "LLD updated" list |
| `git show 11ff810a -- crates/ocelli-geom/tests/` added-line citation grep | HEAD | now | only `F-211`, `F-241`, `F-263` cited, no `F-073`, `F-076`, `F-077`, `F-078`, no PS3.3 clause |
| `sed -n '1987,$p' examples/folder-viewer/tests/measure.rs` citation grep | working tree | now | `10.7.1.3` x2, `C.11.1`, `C.7.5.1.1.2`, `C.7.6.2`, no `F-07x` |
| `grep 'PS3.6\|vm::' crates/ocelli-dicom/tests/metadata_rows.rs` | working tree | now | no hit |
| `ls -la crates/ocelli-wasm/pkg-decode/ocelli_wasm_bg.wasm`, `cat ci/wasm-decode-size.json` | build output 2026-11-23 11:30 | now | 2410896 bytes, the `.d.ts` names `waveform` 4 times. Record note attributes the whole re-baseline to F-249 |
| `git branch -r` | remotes | now | no `origin/sprint/s48`, so no CI run of this branch exists |
| `.claude/reviews/F-248-final-tree-pass-1.md` Evidence row | prior receipt | read | "AC11 gate viewer-browser, AC19 bench: not run, none on HEAD" |
| `.claude/reviews/F-265-final-tree-pass-1.md` Limitations | prior receipt | read | "AC24 (the CI viewer-browser run on a host with no GPU) ... have no receipt on this tree" |

## Defects

### D1, F-263's fixture provenance names citations its fixtures do not carry

**Where**: `docs/sprints/AS_BUILT.md:6367`
**What**: the field says each measure fixture cites PS3.3 10.7.1.3, C.11.1
and C.7.5.1.1.2 "with the F-073, F-076, F-077 and F-078 local rules for the
shape arithmetic". That is the plan's Tests row (`F-263-design.md:1647`)
copied verbatim.
**Actual**: the circle fixture (`examples/folder-viewer/tests/measure.rs:1991`
to `:1995`) cites C.11.1, 10.7.1.3 through C.7.6.2 and C.7.5.1.1.2. The
height case cites 10.7.1.3 and `HeightTool.js`. The spline fixtures (both
`tests/measure.rs` and `crates/ocelli-geom/tests/measure.rs`) cite the plan's
exact rational arithmetic over the transcribed cornerstone bases and
`LinearSpline.js`. The livewire fixtures cite the `LivewireScissors.js`
transcription. No new F-263 fixture cites F-073, F-076, F-077 or F-078, and
F-078 (ETDRS) is the rule of P1-AC5, which is carried open.
**Why it is wrong**: the review brief and complete-feature step 1 require the
field to name what each fixture actually cites. A false provenance line is
exactly the record HLD 27.2 R2 relies on.
**Scope and regression**: metadata only. Smallest fix: rewrite the sentence
per fixture group as above and drop the four F-IDs. Related concern for the
owner, not counted here: the P1-AC15 LINEAR bounds fixture
(`tests/measure.rs:2388` to `:2395`) states VOI LINEAR arithmetic and cites
no PS3.3 C.11.2.1.2.1 clause.

### D2, F-249's fixture provenance cites PS3.6 Table 6-1 that no fixture cites

**Where**: `docs/sprints/AS_BUILT.md:6326`
**What**: "and PS3.6 Table 6-1 through the tree's own transcription at
conformance/vm.rs".
**Actual**: `crates/ocelli-dicom/tests/metadata_rows.rs` never cites PS3.6 or
`vm.rs`, and its module header (lines 3 to 6) lists PS3.5 6.4 and 7.5 for
multiplicity. The `vm` values it asserts are stored counts (`Some(2)` for a
two-valued DS at line 276), not dictionary VM. Every other clause in the
sentence is present in the file.
**Scope and regression**: delete the PS3.6 clause.

### D3, F-248's AC19 is listed as an added test while it was never run

**Where**: `docs/sprints/AS_BUILT.md:6296` and `:6312`
**What**: "Tests added" lists "External measurement row AC19 through node
tools/bench/run.mjs --compare ...", and Notes says a missing host "keeps the
row open as a missing observation" without saying whether that happened.
**Actual**: the F-248 final-tree record says AC19 was "not run, none on
HEAD", and `S48-sprint-review-viewer.md:29` lists AC19 as remaining. No bench
figure exists.
**Why it is wrong**: complete-feature precondition 6. An unperformed
measurement must not read as done, and a done story needs either the
measurement or a recorded scope change.
**Scope and regression**: state that AC19 was not run and no figure was
acquired, and name the authority under which the story closes without it
(for example the operator's standing deferral of performance and memory
acquisitions, as F-263 does for P1-AC14). If no such authority covers AC19,
the story is not completable.

### D4, F-263's open remote row SH-AC1 is not named

**Where**: `docs/sprints/AS_BUILT.md:6374`
**What**: Notes names P1-AC5, P1-AC8, D9, the chord, P1-AC14, P1-AC4 and the
SIGMOID browser half.
**Actual**: SH-AC1 (`F-263-design.md:1380`), the remote frame refusing every
new control by name, has evidence stage "Integrated browser, after F-202
lands". F-202 is carried, no browser suite drives a new F-263 control on a
remote cell (no `remote` match in `marks-tools.mjs` or `marks.mjs`), and the
S48 viewer review lists SH-AC1 as partial.
**Scope and regression**: name SH-AC1 as depending on F-202 and re-verified
when it lands, as the F-265 entry does for its remote rows.

### D5, F-265's tier C answer cites a CI observation that has not happened

**Where**: `docs/sprints/AS_BUILT.md:6387`
**What**: "the forced no GPU case being the `viewer-browser` CI job on
`ubuntu-latest`, which draws the traces".
**Actual**: `sprint/s48` has no remote branch, so CI has never run this
suite, and the F-265 final-tree record says AC24 "ha[s] no receipt on this
tree". The entry's Notes do not name AC24 as open.
**Why it is wrong**: an observation stated as made, precondition 6.
**Scope and regression**: say the CI job is the declared AC24 evidence and
has not run on this branch, and name AC24 in Notes as owed at the first CI
run, or supply a local no-GPU receipt.

### D6, F-265 claims a decode budget re-baseline the record does not carry

**Where**: `docs/sprints/AS_BUILT.md:6391`
**What**: "The decode budget is re-baselined once through the accept path".
**Actual**: `ci/wasm-decode-size.json` holds F-249's 2410896-byte record of
2026-11-21 and names F-249's walk as the whole cause.
`docs/lld/build-targets.md:76` to `:83` says the record re-baselined twice,
F-202 then F-249, and that F-265's exports add no crate. The built module of
2026-11-23 is 2410896 bytes with the waveform exports present. No F-265
re-baseline exists.
**Scope and regression**: replace with "No F-265 re-baseline was made. The
module measured for F-249's record already carries `waveform_staged` and
`waveform_ptr`." The record note's sole-cause attribution to F-249 is a
related inaccuracy for the record's owner.

### D7, F-275's Notes give present-tense scheduling that the landing has falsified

**Where**: `docs/sprints/AS_BUILT.md:6447`
**What**: "The page edit waits for F-245 to close and does not run beside
F-280", "If F-280 lands first, ...", "Safe order per the plan: after F-245
closes, before F-280 starts".
**Actual**: the F-275 page edit is in the tree (`page.html:6605`, `:6739`,
`:6875`), F-245 is carried and not closed, and F-280 has also landed.
These are the plan's planning lines (`F-275-design.md:330` and `:335`)
copied as future guidance.
**Scope and regression**: delete the three sentences, or replace them with
what happened: the edit landed on F-245's integrated state, and F-280 landed
after it, keeping the rule and the AC8 and AC9 pins.

### D8, the F-280 CHANGELOG line drops the remote exception

**Where**: `CHANGELOG.md:737`
**What**: "The folder viewer routes every window change ... through one
per-viewport commit, so a refused window leaves the image and window as they
were and a late reply never paints over a newer choice."
**Actual**: the AS_BUILT entry (`:6503`), the More row (`more.html:192`,
marked Partial) and `docs/lld/viewport.md` all state the rule holds on local
cells only, and a remote cell redraws each frame at its own window, so a
drag lasts until the next frame step. This is the same defect the F-280
final-tree pass 1 D1 found in More and the LLD, now in a new line.
**Scope and regression**: open the line with "In the local folder viewer",
as the F-274, F-275 and F-279 lines do, or add the remote sentence.

## Smells

### S1, the run state records no review pass for the nine completed stories

**Where**: sprint run state, read through `scripts/sprint_workflow.py`
**What**: `status` shows `-` in the reviews column for all nine, and
`close-preflight` fails with "has no recorded review pass" for each and "no
sprint-scope review recorded". The AS_BUILT Verification fields cite the
clean `S48-final-round4-pass-5.md`, which the run state does not hold.
**Failure mechanism**: `/close-sprint` refuses on these lines.
**Fix**: `record-review` per story at the clearing pass and
`record-sprint-review` for the staged final tree, after this pass's
remediation is itself reviewed.

### S2, F-248's remote histogram follow-up has no row

**Where**: `docs/sprints/AS_BUILT.md:6312`
**What**: "a follow-up backlog row was to be filed at F-202's integration".
F-202 is integrated, and no backlog row for remote histograms exists (the
only histogram rows are F-075, F-128 and F-248).
**Failure mechanism**: a deferred capability with no owner, and phrasing that
reads as if filed.
**Fix**: file the row the plan specifies (`F-248-design.md:1535` to `:1543`)
or say plainly it is not yet filed and who files it.

## Nitpicks

- `docs/sprints/AS_BUILT.md:6469`: "No LLD file documents `/region`" while
  `docs/lld/cache.md:330` names `/region` in the flight sentence. "No LLD file
  documents the region route's walk" is exact.
- `docs/sprints/AS_BUILT.md:6417`: F-274's "Deviations from the design plan"
  defers to "the actual review record", which exists at
  `.claude/reviews/F-274-final-tree-pass-1.md`. Fill it from that record.
- `docs/sprints/AS_BUILT.md:6296`: F-248's fixture list omits AC10, and the
  browser list omits AC21, both of which the final-tree record executed.

## Verified clean

- SPRINT_TRACKER: nine rows, Days actual `not measured`, Est equals the
  BACKLOG estimate for each (3w, 4w, 2w, 6w, 6w, 2w, 1w, 1w, 1w), date
  2026-11-23.
- BACKLOG: exactly the nine rows move to `done` (F-274, F-275, F-279, F-280
  from the S48 table, F-248, F-249, F-250, F-263, F-265 from M21). The only
  other row change is the new F-288 row, `pending`, and the counting note.
- CURRENT_SPRINT: the nine show `done`. F-202, F-241, F-242, F-245, F-247,
  F-270 and F-277 show `carried`, each with a reason under "## Carried
  forward from S48", as do the earlier F-246, F-273 and F-278.
- LLD lists: each entry's "LLD updated" matches the files whose contributed
  line holds that F-ID (F-248 cache, public-api. F-249 build-targets,
  dicom-ingest, dicomweb, public-api. F-250 dicom-ingest,
  feature-availability. F-263 geometry, public-api, feature-availability.
  F-265 the four named. F-274 viewport. F-275 cache. F-279 cache,
  pixel-pipeline, public-api. F-280 series-open, viewport). The negative
  claims (geometry.md has no F-248, pixel-pipeline and benchmarks have no
  F-275, `docs/lld/README.md` has no contributed F-ID list) hold.
- Fixture provenance true as written for F-248 (C.11.1, C.7.5.1.1.2,
  C.7.6.16, F-075, F-211 present in `tests/measure.rs:1319` onward), F-250
  (PS3.5 6.2, F.2.2, F.2.5 in `tests/compare.rs`), F-265 (C.10.9.1.7,
  C.10.9.1.4.2, C.10.9.1.6, PS3.5 6.2 in `tests/waveform.rs`, AC29 floor rule
  in `waveform.test.ts:806` onward), F-279 (Rec. 709 in `colour_region.rs`,
  C.11.2.1.2.1 in `colour.mjs:7`, C.7.6.3.1.2 in `shape.rs`), F-280
  (`window.mjs:11` to `:17`, C.11.6 at `:1264` and `:1644`), and the "no
  pixel arithmetic" statements of F-274 and F-275.
- Tier coverage names A, B and C in all nine entries.
- Notes carry F-263's four rows to F-283, F-265 AC26 to F-288 and its remote
  rows to F-202 and F-245, and F-280's remote-window exception.
- User-facing documentation line references checked by `sed`: README 371,
  409 to 412, 484 to 498, 558, 592, 736 to 747, 783. More 161, 178, 179,
  189, 190, 192, 236, 238, 456, 491, 498. Use 627, 667, 798, 871, 920. Each
  holds the content named, within a line.
- Every file listed under "Crates / packages modified" for the nine entries
  exists, and the stated line counts of `metadata_rows.rs`, `remote.rs`,
  `histogram.mjs`, `metadata.mjs` and HEAD's `compare.rs` match.
- CHANGELOG lines 729 to 736 match the behaviour described and duplicate no
  older line. The older "metadata browser ... read unavailable" line (37)
  describes `examples/viewer-react`, which still renders that text.

## Limitations and handoff

- No test, gate or build was run. Per-story test receipts are the final-tree
  records' and the round passes'.
- The "Verification" fields describe a feature profile on the final staged
  tree that has not yet run. They become true only if `/verify` runs on the
  staged completion tree.
- Not re-adjudicated: the S48 viewer review's other F-263 partial rows
  (P1-AC6, P1-AC7, P1-AC11, P1-AC13, P1-AC15, P1-AC17, SH-AC4), which later
  passes treated.
- Next owner: the coordinator applies D1 to D8 and S1, S2, then a fresh
  independent pass reviews those edits.
