# S48 completion metadata review, pass 2

**Reviewed**: working tree on branch `sprint/s48` at HEAD `57008d7d`, with
the uncommitted diff. Scope is the nine completion entries at
`docs/sprints/AS_BUILT.md` lines 6286 to 6503 and the nine new `CHANGELOG.md`
lines 729 to 737, after the GLM fix round for pass 1
(`.claude/reviews/S48-completion-metadata-pass-1.md`). Nothing is staged, so
the fix round cannot be isolated by `git diff`. Every pass 1 trigger was
replayed against the current text, and all nine entries were read again in
full.
**Author / reviewer**: metadata by the coordinator, fix round by GLM. Reviewer
is an independent Claude microscope agent that wrote none of the metadata,
the fix round, the plans or the code.
**Result**: 2 defects, 0 smells, 3 nitpicks

## Acceptance challenged

- Each of pass 1's D1 to D8, S2 and the three nitpicks, replayed against the
  file and line it names.
- The operator rulings of 2026-11-23 (`.claude/scratch/S48-run.json`,
  `operator_rulings_20261123`): F-248 AC19 deferred to the S49 measurement
  batch, F-265 AC24 owed to the first CI run after push, F-265 AC26 carried
  to F-288, F-265 remote rows resting on F-202 and F-245.
- Every sentence in the nine entries that states a measurement, a CI run,
  a bench row or a comparison, against its receipt.
- The new fixture provenance text for F-263 and F-249 against the fixture
  files' own citations.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|---|---|---|---|
| `python3 scripts/prose_check.py` | working tree | now | 0. clean over 1960 files |
| `python3 scripts/backlog_check.py` | working tree | now | 0. `OK: 311 F-IDs, 206 done` |
| grep `HeightTool`, `LivewireScissors`, `LinearSpline`, `C.18.6`, `C.7.6.2`, `exact rational`, `F-07[3678]` over the F-263 fixture files | working tree | now | `measure.rs:1993` to `:1995` (C.11.1, 10.7.1.3 through C.7.6.2, C.7.5.1.1.2), `:2145` (HeightTool.js 329 to 335), `livewire.rs:144` (LivewireScissors.js 123 to 278), `geom/tests/measure.rs:510`, `:620` and `measure.rs:2192`, `:2195` (exact rational, LinearSpline.js), `mark-documents.test.ts:25`, `:28`, `:1084` (C.18.6-1, C.18.6.1.2). No new F-263 fixture cites F-073, F-076, F-077 or F-078 |
| `sed -n 232,242p docs/lld/geometry.md`, plan lines 1825 to 1840 | working tree | now | P1-AC4 comparison recorded in the LLD, D14 is the HLD decision named in the plan's correction |
| `examples/folder-viewer/src/page-spline.test.ts` review D1 and D2 cases | working tree | now (read) | D1 cases at `:83` and `:99`, D2 case at `:169` |
| `cat ci/wasm-decode-size.json`, `ls -la` and `gzip -9 -c ... \| wc -c` on `pkg-decode/ocelli_wasm_bg.wasm`, grep `waveform` in its `.d.ts` | build output 2026-11-23 11:30 | now | 2410896 bytes, gzip -9 1032615, `waveform_staged` and `waveform_ptr` exported. Record dated 2026-11-21 names F-249 only |
| `git branch -r \| grep -c s48` | remotes | now | 0, no CI run of this branch exists |
| `S48-final-round1-pass-2.md:39` | prior receipt | read | coordinator receipt, viewer-browser up to `compare.mjs` green, which includes the waveform suites by `bin/ocelli.sh:357` to `:366` order |
| page.html lines 6605, 6739, 6875 | working tree | now | each opens an F-275 comment |
| `sed -n 729,737p CHANGELOG.md`, `more.html:192` | working tree | now | F-280 line opens "In the local folder viewer". More row is Partial with the remote sentence |
| `ci/bench-baseline.json` host classes | working tree | now | F-216 entries under `darwin\|27.0.0\|arm64\|Apple_M4_Max\|16\|51539607552` |
| `more.html:162`, the F-265 row, and a search of More, README and Use for `runner`, `bench`, `F-285` | working tree | now | row is Partial, says "The measured cornerstone comparison for this feature is pending" and "No waveform timing is published". No `runner` or `F-285` in any of the three |
| `F-265-design.md:265`, `:1838` | working tree | now | option (b): "Name the missing runner in More", "AC26 names the bench absence in the More row" |
| `.claude/reviews/F-274-final-tree-pass-1.md` lines 1 to 12 | prior receipt | read | 0 defects, records the chooseWindow reshape, `from: "manual"` and `fileWindowNumbers` byte for byte |

## Pass 1 findings, replayed

| Pass 1 | Trigger replayed | Status |
|---|---|---|
| D1, F-263 provenance | `AS_BUILT.md:6367` now cites per fixture group, each citation found in its file, the four F-IDs gone | closed |
| D2, F-249 PS3.6 | `:6326` has no PS3.6 or `vm.rs` clause | closed |
| D3, F-248 AC19 | `:6296` no longer lists AC19 as a test. `:6312` says it was not run and names the operator deferral of 2026-11-23 to the S49 measurement batch, matching the ruling | closed |
| D4, F-263 SH-AC1 | `:6374` names SH-AC1 as depending on F-202 and carried to S49 | closed |
| D5, F-265 CI claim | `:6387` says the CI run has not happened because the branch is not pushed. `:6391` names AC24 owed to the first CI run by the ruling | closed |
| D6, F-265 re-baseline | `:6391` says no separate F-265 re-baseline exists and the measured module carries the two exports. Byte equality of today's build with the record supports it | closed |
| D7, F-275 scheduling | `:6447` states where the edit landed and that F-280 landed after it, no future guidance left | closed |
| D8, F-280 CHANGELOG | `CHANGELOG.md:737` opens "In the local folder viewer" | closed |
| S2, F-248 follow-up | `:6312` says plainly no row is filed and names F-202's completion in S49 as the filing point | closed, see N1 |
| N, `/region` | `:6469` says "the region route's walk" | closed |
| N, F-274 deviations | `:6417` filled from the final-tree record, which agrees | closed |
| N, F-248 AC10 and AC21 | `:6296` lists both | closed |
| S1, run state | coordinator step after this pass, out of scope | not reviewed |

## Defects

### D1, F-265's documentation field says More carries the measured cornerstone comparison

**Where**: `docs/sprints/AS_BUILT.md:6389`
**What**: "`more.html`'s F-265 row moves from "Not yet" to the delivered state
with the supported set, the refusals, the floor list, the zero-skew ruling
and the measured cornerstone comparison".
**Actual**: `more.html:162` is marked Partial and says "The measured
cornerstone comparison for this feature is pending". The operator ruling of
2026-11-23 carries AC26's measured comparison to F-288 in S49, and the same
entry's Notes at `:6391` say the More row keeps saying it is pending.
**Why it is wrong**: complete-feature precondition 6 and the ruling's
"nothing claims either performed". The sentence reads as a measurement made
and documented, and contradicts its own entry.
**Scope and regression**: metadata only. Smallest fix: replace "moves from
"Not yet" to the delivered state with ... and the measured cornerstone
comparison" with "moves from "Not yet" to Partial with the supported set,
the refusals, the floor list and the zero-skew ruling, states the measured
cornerstone comparison is pending". Not established whether the fix round
touched this sentence. Pass 1 did not list it as clean.

### D2, F-265's Notes say More names the missing runner, and it does not

**Where**: `docs/sprints/AS_BUILT.md:6391`
**What**: "No bench row exists by the operator's option (b), the missing
runner is named in More".
**Actual**: no occurrence of `runner` or `F-285` in `more.html`, `README.md`
or `use.html`. The F-265 row says only "No waveform timing is published".
The plan's option (b) at `F-265-design.md:265` asked More to name the
missing runner.
**Why it is wrong**: a false claim in prose, which the severity table makes
a defect. Either the entry or the More row is wrong.
**Scope and regression**: smallest fix in the entry: "the More row states
that no waveform timing is published". If the operator wants option (b)'s
wording honoured, the More edit belongs to `/implement-feature` section 7
with its own review, not to this metadata. Pre-existing sentence as far as
can be told, not a fix round regression.

## Smells

None.

## Nitpicks

- N1, `docs/sprints/AS_BUILT.md:6312`: "F-202's completion in S49 files the
  remote histogram follow-up" has no pointer on F-202's own path. F-202's
  carry reason in `docs/sprints/CURRENT_SPRINT.md` and its plan do not
  mention it, and F-248's plan placed the filing at F-202's integration,
  which has already happened. One clause in F-202's carry reason would make
  the hand-off discoverable.
- N2, `docs/sprints/AS_BUILT.md:6380`: "`docs/hld/B-parity-surface.md` line 24
  ... gains its ECG entry". That file is unchanged since S01. The plan's
  wording, "establishes the ECG entry of that row", is exact.
- N3, `docs/sprints/AS_BUILT.md:6447`: "the three F-275 comment sites" is
  true of comments opening with F-275, but `page.html:6692` also names
  F-275's discard rounds. Harmless as written.

## Verified clean

- All of pass 1's D1 to D8, S2 and three nitpicks closed by replay, table
  above.
- F-248 Notes: the AC19 sentence matches the ruling and claims no figure.
  The host class matches `ci/bench-baseline.json`'s F-216 entries and the
  plan's AC19 row.
- F-249 Notes: 2410896 bytes and 1032615 with gzip -9 reproduced now. The
  F-249 test location `tests/remote_waveform.rs` holds the F-249 metadata
  refusal case at `:396`. Line counts 1846, 2566, 1502 and 2021 match.
- F-263 Notes: P1-AC4's recorded comparison is in `geometry.md:232` onward,
  D14 is the HLD decision as the plan's correction names it, review D1 and
  D2 regressions are present, and F-283 and F-284 rows exist at S49 with
  5w and 3w.
- F-265 Notes: the AC26, AC24 and remote-row sentences match the rulings.
  F-288 is `pending` in S49, F-285 is unscheduled. Tier C's "the same
  suites pass locally" rests on the coordinator's round 1 receipt, which
  covers the waveform suites. use.html's 1747.625 s limit is at `:1025`.
- F-275 Notes: the three line numbers open F-275 comments.
- No entry claims an unperformed measurement or CI run as done, apart from
  D1.
- CHANGELOG 729 to 737: the F-280 line now carries the local scope. The
  other eight lines were not touched by the fix round and were not
  re-adjudicated.
- `prose_check.py` and `backlog_check.py` exit 0.

## Limitations and handoff

- The fix round is uncommitted and unstaged, so which sentences it touched
  could not be read from a diff. Both defects may predate it.
- No test, gate or build was run. Test receipts cited are prior ones.
- The "Verification" fields still describe a feature profile on the final
  staged tree that has not run, as pass 1 noted.
- Pass 1's S1 is the coordinator's next step and was not reviewed.
- Next owner: the coordinator applies D1 and D2, then a fresh independent
  pass replays both triggers.
