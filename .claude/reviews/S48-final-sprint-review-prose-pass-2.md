# S48 final whole-sprint review, prose and ledgers, pass 2

**Reviewed**: `sprint/s48` HEAD `e358faa66b8b8f91e5a9ffd43eae4bf65061431a` plus the uncommitted fix round in the working tree (20 modified paths, nothing staged). Prose scope `git diff -- CLAUDE.md CHANGELOG.md README.md docs examples/folder-viewer/src/more.html examples/folder-viewer/src/use.html`, plus `scripts/pin_and_size_check.py` and its test as ledger writers, and the coordinator's run-state and branch actions.
**Author / reviewer**: fixes by GLM and the Claude coordinator. This pass is a Claude microscope subagent that wrote none of the fixes and none of the pass 1 records. Read-only. No cargo, npm, node suite, build or `bin/ocelli.sh`, because another reviewer is running browser suites in this tree. Only pure-python checks ran. Nothing edited, staged or committed apart from this gitignored file.
**Result**: 6 defects, 1 smell, 5 nitpicks

## Acceptance challenged

- Pass 1 findings replayed by their own triggers: crosscutting D1 to D8, S1 and N1 to N4, viewer S1 and D1's README and More sentences, video D1 and its CHANGELOG note.
- CLAUDE.md's new counts, recomputed from `crates/ocelli-codec/tests/registry.rs` and `corpus/manifest.tsv` with a script rather than read.
- The three new CHANGELOG Unreleased bullets against README `:171-175`, `:313-344`, `:365` and More `:159`, `:184`, with the question "does any line claim a carried story done, or drop a limit the user docs state".
- SPRINT_PLAN wave rows recomputed from the sprint tables and from `allocation.json` by milestone. The two bases give different answers, and the rows now mix them. See D3.
- The F-270 carry reason, and whether tracked prose repeats the 11ff810a message's "Integrated and carried to S49: ... F-270".
- More rows F-274 and F-275 against the legend at `more.html:138`.
- The fix round's own new sentences: BACKLOG counting rule, build-targets `:125-137`, corpus.md `:79-84`, the README and More histogram waveform sentences, the README and More decode-split sentences.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|---|---|---|---|
| `python3 scripts/prose_check.py` | working tree | now | 0, clean over 1977 files |
| `python3 scripts/backlog_check.py` | working tree | now | 0, 311 F-IDs, 206 done |
| `python3 scripts/deviation_check.py` | working tree | now | 0, 35 deviations |
| `python3 scripts/gen_sprint_plan.py --check` | working tree | now | 0, 275 planned F-IDs, 21 milestone lines, 80 goal lines match |
| `python3 scripts/guard_census.py` | working tree | now | **1**. "catalogue entry `pins` grew from 103 refusal site(s) to 104". `ci/guard-probe-budget.json:363` says 103. Pass 1 ran it at 0 on HEAD |
| `python3 scripts/sprint_workflow.py status` | `.claude/scratch/S48-run.json` | now | 0, carried 10, completed 12. The nine stories crosscutting D1 named read `completed` |
| `python3 scripts/sprint_workflow.py close-preflight S48` | run state, working tree | now | 1, exactly three lines: no sprint-scope review, no sprint-profile verification, working tree not clean. No trailer line, since `check-commit` is a separate preflight item |
| Script over `registry.rs` `VIDEO_SYNTAXES` and the manifest | working tree | now | 145 rows, 25 distinct syntaxes, 19 image and 6 video (`.100`, `.100.1`, `.102`, `.102.1`, `.107`, `.108`). `registry.rs:568`, `:572`, `:574`, `:595`, `:597` assert 35, 16, 19, 17, 2. No file asserts 6 |
| Script over SPRINT_PLAN sprint tables, and over `allocation.json` by sprint and milestone | working tree | now | Tables: S47 8/13, S48 22/75, S49 10/40, S50 8/32. M21 only: S47 2/5, S48 9/38, S49 10/40, S50 7/30 |
| `git branch -v`, `git log` on `work/f-270-candidate` | refs | now | 9abe766f tree 6f60ffff, parent 1141f48b tree a9787d54, parent bcb40b67 |
| `git grep -n F-270` outside `.claude/` and the plan files | working tree | now | BACKLOG `:396`, CURRENT_SPRINT `:21`, `:73`, `:193`, D-31, AS_BUILT `:6250`, More `:219`. None says F-270 is integrated |
| `git diff main..HEAD -- corpus/decode-digests.tsv`, `git show main:scripts/corpus_synth.py` | main and HEAD | now | 8 HTJ2K rows, every decode digest identical old to new, OpenJPH 0.31.0 on main, 0.33.0 at `corpus_synth.py:1416`, `ci.yml:320` |

## Defects

### D1, the guards gate is red on the fix tree
**Where**: `scripts/pin_and_size_check.py:874-880`, against `ci/guard-probe-budget.json:363`
**Trigger**: `python3 scripts/guard_census.py`
**Expected**: 0, as at HEAD in pass 1.
**Actual**: exit 1, "catalogue entry `pins` grew from 103 refusal site(s) to 104". The new refusal is the video record `ceiling_bytes` mismatch added for video S1. The census runs in the `guards` arm (`bin/ocelli.sh:500`), which the floor runs.
**Why it is wrong**: the census's rule that a guard arrives with its probe or a declared omission. A floor gate that fails on the tree cannot be verified or closed.
**Smallest fix**: add a probe for that refusal in `scripts/guards/catalogue.py`, or declare why it needs none, and re-record with `python3 scripts/guard_census.py --record` in the same diff.

### D2, the BACKLOG counting rule calls F-286 and F-287 benchmark follow-ups
**Where**: `docs/sprints/BACKLOG.md:67`
**Trigger**: read the fix sentence against rows `:408` and `:409`.
**Expected**: crosscutting N3 asked that the rule name F-286 and F-287 as unscheduled Phase 1 rows.
**Actual**: "F-285 is an unscheduled Phase 1 benchmark follow-up, as are F-286 and F-287". F-286 is overlay alpha compositing on shared targets (E19.11) and F-287 is the pin-probe toolchain contract (E19.12). Neither is a benchmark follow-up. `allocation.json` gives both `P1` with no sprint, so "unscheduled Phase 1" is right.
**Smallest fix**: "F-285 is an unscheduled Phase 1 benchmark follow-up, F-286 and F-287 are unscheduled Phase 1 hardening follow-ups, and F-288's ...".

### D3, the S47 and S48 wave rows now count stories the prose says are outside the waves
**Where**: `docs/sprints/SPRINT_PLAN.md:130-131`, against `:119-121` and `:133`
**Trigger**: recompute each wave row from its sprint table and from the allocation.
**Expected**: one basis for all four rows that agrees with `:119-121`: "F-266 to F-272 ... They are outside those authorized wave estimates", with F-273 and F-274 to F-280 filed "beside these waves the same way".
**Actual**: S47 "8 | 13" and S48 "22 | 75" are the whole sprint tables, so they include F-266 to F-269, F-272, F-270, F-271 and F-273 to F-282. S50 "7 | 30" still leaves out F-276, which sits in the S50 table (8 stories, 32w). S49 "10 | 40" holds on either basis. The table is on two bases and the prose above it describes neither the new rows nor their mix. `gen_sprint_plan.py --check` does not read this table.
**Smallest fix**: put S47 and S48 back on the stated basis, wave stories only. S47 is F-204, F-205 and F-235, which is 3 stories and 7w. S48 is F-202, F-241, F-242, F-245 to F-250, F-263 and F-265, which is 11 stories and 58w. Trim both deliverable cells to match. The other option is to say in `:124-126` that the rows now count every story in the sprint, and set S50 to 8 and 32.

### D4, the CHANGELOG video bullet drops two limits the user docs state
**Where**: `CHANGELOG.md:738`
**Trigger**: read the bullet against README `:313-334` and More `:184`, and against its two sibling bullets at `:739-740`.
**Expected**: crosscutting D5 asked for each bullet to state the README's own limits and that the story is still in progress.
**Actual**: there is no in-progress sentence, although F-241 and F-242 are `in-progress` in BACKLOG `:394-395` and carried in run state. Both sibling bullets have one. The bullet also says MPEG-2 "decodes in Rust ... in the folder viewer in the local process" with no mention that a MONOCHROME2 MPEG-2 file does not display there. README `:333-334` says "A MONOCHROME2 MPEG-2 file does not yet display in the folder viewer", and More `:184` says the same. Release notes rendered from this section would claim folder viewer MPEG-2 playback with no limit.
**Smallest fix**: append "A MONOCHROME2 MPEG-2 file does not yet display in the folder viewer. These stories are still in progress."

### D5, CLAUDE.md says registry.rs asserts a count it does not
**Where**: `CLAUDE.md:186-189`
**Trigger**: `grep` `registry.rs` for the corpus and for six, then recompute the corpus syntaxes.
**Expected**: every number the sentence attributes to `crates/ocelli-codec/tests/registry.rs` is asserted there.
**Actual**: "covering all nineteen image transfer syntaxes and six of the sixteen video ones the codec registry knows, with those counts asserted in `crates/ocelli-codec/tests/registry.rs`". The test asserts 19 and 16 (`:572`, `:574`), but it asserts nothing about the corpus. The six is true today because the manifest has six video syntaxes, but nothing asserts it. `corpus_check.py --coverage` checks the twelve video cases (`:323-333`), not a syntax count. This is a number about a file's contents written beside that file, which is the pattern the bullet's own next sentence warns against. A video row under a seventh syntax would make it stale and nothing would go red. The rest of D4 holds: 19, 16 and 17-of-19-image are right.
**Smallest fix**, which needs operator approval: "covering all nineteen image transfer syntaxes the codec registry knows and some of its sixteen video ones, both registry counts asserted in `crates/ocelli-codec/tests/registry.rs`". Or delete the video clause.

### D6, `--accept-video` now writes the old artifact's hash and provenance as the new record's
**Where**: `scripts/pin_and_size_check.py:889-929` (`VIDEO_ACCEPT_CARRIED_KEYS`, `record.update(carried)`), and `scripts/tests/test_pin_and_size_check.py:616` and `:632`
**Trigger**: run `--accept-video` on any new `pkg-video`. The test does this with a 4-byte module.
**Expected**: video S1 asked for the history and provenance to be kept, and kept as history. The top-level keys of the new record describe the new measurement.
**Actual**: `artifact_sha256`, `cause`, `deltas` and `source_provenance` are copied from the old record to the top level, beside the new `bytes` and `ceiling_bytes`. So after an accept, the record's top-level `artifact_sha256` is `cc8dd3f9...`, the hash of the 2,943,774-byte module, sitting next to a different byte count. The `deltas` and `cause` describe the old amendment. `measured_history` gets no entry for the outgoing measurement either, so it is only preserved under `previous_record`. The new test asserts the stale hash at the top level (`:632`), so the test now locks the wrong record in. No prose describes `--accept-video`, so this is the ledger alone.
**Smallest fix**: keep the whole prior record under `previous_record` (already done) and carry only `measured_history` to the top level, with the outgoing `bytes` and `artifact_sha256` appended to it. Do not copy `artifact_sha256`, `deltas`, `cause` or `source_provenance` to the top level. Make the test assert that the top-level `artifact_sha256` is absent, or equals the new module's digest. This belongs to the video aspect's next pass too.

## Smells

### S1, still open: the F-270 carry reason does not name the pinned branch
**Where**: `docs/sprints/CURRENT_SPRINT.md:193-194`
**Trigger**: crosscutting S1's second half.
**Expected**: one sentence saying that no F-270 code is in the S48 tree and that the reviewed candidate is on a named branch, as F-277's reason does at `:196-199`.
**Actual**: unchanged from pass 1: "Carried to S49 by the operator closing S48 with the ready set. Its AC12 acceptance needs a quiet host." The pin itself is done and checked: `work/f-270-candidate` at 9abe766f, tree 6f60ffff, over 1141f48b, tree a9787d54, over bcb40b67. But nothing tracked names it, and `work/f-270-glm` still points at the design-approval commit, a name S49 is more likely to try first.
**Failure mechanism**: S49 resumes from `CURRENT_SPRINT.md` and finds no pointer, so the reviewed decoder is found only by someone who already knows the branch.
**Smallest fix**: append "No F-270 code is in the S48 tree. The reviewed candidate is kept on branch work/f-270-candidate for S49 to resume." The plan's `## Carried to S49` at `.claude/plans/F-270-design.md:589-592` could carry the same sentence.

## Nitpicks

- **N1.** The fix added F-241 and F-242 to the `codecs.md` header and F-241 to `benchmarks.md`, and moved both dates. The `docs/lld/README.md` index rows (`:32` ends F-243, `:50` ends F-245) were not touched. README `:17-18` says "edit its header line and its row here in the same hand", so the fix created a header and index disagreement. `corpus.md`'s date moved, but its F-ID line still names neither F-241 nor F-242 for the synthetic video cases.
- **N2.** Crosscutting N4 is only half done. `CURRENT_SPRINT.md:83-86` still has "entries,46", "recorded63a4 tree:133", "written,74", "passes,59" and "and0 absent".
- **N3.** The CLAUDE.md rewrap leaves `:203` at 89 columns ("unavailable by design: PS3.5 A.5 deflates the whole data set rather than a frame, so it").
- **N4.** `CHANGELOG.md:739` and `:740` end with the same sentence word for word ("The remote display does not yet apply display shutters or overlay planes, and a remote frame says so on screen."). Once is enough.
- **N5.** More `:189` (F-274) is now Implemented, and the legend says "with the limits named", but the row names none. README `:408-418` gives three: a preset copies only where offered, windows copy only between images of the same colour kind, and remote and waveform cells are skipped. That is not a stated-gap failure, since F-274 is done. It is a thinner row than its neighbours.

## Verified clean

- **Crosscutting D1** closed: status shows all nine `completed`, and close-preflight no longer lists them.
- **D2** closed: `BACKLOG.md:433` F-246 reads S48.
- **D3** closed: F-242 `:395` and F-247 `:434` read `in-progress`.
- **D4** closed in substance: 19 image, 16 video, 35 known, 17 of the 19 image available, 2 unregistered. D5 above concerns only the attribution clause.
- **D5** partly closed. Three bullets exist. The overlays bullet matches README `:171-175`, More `:159` and the `toggle-overlays` control at `page.html:882`. The remote bullet matches README `:365` word for word. Removing "Remote images are not displayed yet." from `:22` is right now that Display draws a remote instance. No added line says a carried story is done. The gap is D4.
- **D6** closed for the prose: `:116-117`, `:122` and `:693` now say "moved to S48 at the S47 close", which agrees with `:690` and the S48 table. The wave rows are D3. **N1** closed: the S48 table separator is under the header.
- **D7** closed: the 16,455-byte sentence is gone, and the paragraph still reads whole.
- **D8** closed and executed: 0.31.0 on main, 0.33.0 at `corpus_synth.py:1416` and `ci.yml:320`, the eight `htj2k_*` file digests changed and all eight decode digests are identical. The 2026-11-23 date matches 11ff810a's author date.
- **Crosscutting S1, first half**: the pin exists as the coordinator described. The second half is S1 above.
- **11ff810a's "Integrated ... F-270"**: no tracked prose repeats it. `CURRENT_SPRINT.md:73-74` says only "reviewed", with completion open. D-31 says "This approval records the intended patch, not completed implementation". BACKLOG says `in-progress`. More `:219` lists F-270 only in the S48 allocation.
- **Viewer S1** closed: More `:189` and `:190` read Implemented, and BACKLOG says both are done.
- **Viewer D1 prose**: README `:745-750` and More `:470` say a local waveform refuses and clears the panel, with the note "Not available on a waveform.". That is the literal `HISTOGRAM_WAVEFORM` at `page.html:1173`, and `histogram.mjs:981` uses it. The code behaviour itself belongs to the viewer pass.
- **Video D1** closed: README `:803-806` and More `:586` qualify the split. H.264 and HEVC use `VideoDecoder`, MPEG-2 decodes in Rust in the MPEG-2 module or the local process. This agrees with D-32 and `video_source.rs:443-447`.
- **build-targets `:125-137`**: `wasm-video` (`bin/ocelli.sh:827-854`) and `wasm-mpeg2` (`:857-877`) both call `wasm_remap_config`. `pin_and_size_check.py:707-716` refuses a present `pkg-video` or `pkg-mpeg2` without a `.wasm`, by name and naming the arm. This closes video N2. The `bin/ocelli.sh:834-836` comment closes video N1.
- **The new `ceiling_bytes` check**: on the current record, `int(2943774 * 1.05)` is 3090962, which equals the stored value, so the check does not fire on HEAD's record.

## Limitations and handoff

- No cargo, npm, browser, wasm or `bin/ocelli.sh` ran. The viewer code fixes (`page.html`, `histogram.mjs`, `window-link.mjs`) and the `video.ts` three-valued module fact were read only to check the prose that describes them. Their behaviour is the viewer and video passes' job. One unconfirmed concern for the video pass: a stream load with a non-MPEG-2 UID records `plain` whatever `moduleUrl` is, so a caller who starts an H.264 stream on the `pkg-mpeg2` build and then opens an MPEG-2 stream is refused before the post. Not reproduced, because vitest was out of bounds.
- `test_pin_and_size_check.py` was not run. It is pure Python, but it was left alone to keep this pass read-only beside the running suites. D6 is reasoned from the source and the test's assertions.
- Not re-derived: everything that pass 1's records verified clean and that the fix round did not touch.
- Next owner: the coordinator fixes D1 to D4, D6 and S1, and the operator approves the CLAUDE.md wording for D5. A fresh pass then reviews the new tree, and the sprint-scope review is recorded only after that.
