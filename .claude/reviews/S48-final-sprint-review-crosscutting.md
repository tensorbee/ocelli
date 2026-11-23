# S48 final whole-sprint review, cross-cutting and ledgers

**Reviewed**: HEAD e358faa6 on `sprint/s48` and its tree, clean working tree, scope `git diff main..HEAD` (12 commits, 0f6e4558 to e358faa6). Aspect: cross-cutting and ledgers.
**Author / reviewer**: the sprint was written by GLM, Codex and the Claude coordinator. This pass is a Claude microscope subagent that wrote none of the diff and none of the earlier S48 records. Read-only: no cargo, npm, browser, wasm or `bin/ocelli.sh` run, because `gate --sprint` was running in this tree. Nothing was edited, staged or committed apart from this gitignored file.
**Result**: 8 defects, 1 smell, 4 nitpicks

## Acceptance challenged

The close-sprint refusal list, item by item, except the gate and review records still in progress (items 2's review and verification parts, 3 and 4). Story closure in run state against the backlog. The backlog sprint cell against the allocation, independently of the existing checks. Tracked prose that states this sprint's state: CLAUDE.md "Current state", SPRINT_PLAN prose, BACKLOG counting rule, LLD present-tense sentences, the CHANGELOG Unreleased section against user-visible changes in the tree. The carried stories' work being recoverable in S49.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|---|---|---|---|
| `python3 scripts/prose_check.py` | HEAD tree | now | 0, clean over 1977 files |
| `python3 scripts/backlog_check.py` | HEAD tree | now | 0, 311 F-IDs, 206 done |
| `python3 scripts/deviation_check.py` | HEAD tree | now | 0, 35 deviations |
| `python3 scripts/gen_sprint_plan.py --check` | HEAD tree | now | 0. Compares SPRINT_PLAN to allocation.json only |
| `python3 scripts/guard_census.py` | HEAD tree | now | 0, 1741 refusals all claimed, 0 watched by nothing |
| `python3 scripts/source_provenance_check.py`, `unsafe_allowlist_check.py` | HEAD tree | now | both 0 |
| `python3 scripts/corpus_check.py`, `--coverage` | corpus/data against manifest | now | 145 verified, 0 missing, 0 mismatched. Coverage complete |
| manifest sha256 against decode-digests file_sha256 | HEAD tree | now | 46 rows, 0 mismatches. The eight HTJ2K decode digests are unchanged from main |
| `python3 scripts/sprint_workflow.py status` | `.claude/scratch/S48-run.json` | now | carried 10, completed 3, reviewed 9 |
| `python3 scripts/sprint_workflow.py close-preflight S48` | run state, HEAD tree | now | 1. "neither completed nor carried: F-248, F-249, F-250, F-263, F-265, F-274, F-275, F-279, F-280", plus the two in-progress record lines |
| backlog sprint cell vs allocation, script over `backlog_check.backlog_rows()` | HEAD tree | now | one mismatch on a scheduled row: F-246 backlog S49, allocation S48 |
| `python3 scripts/verify_ledger.py check-commit HEAD` | e358faa6 | now | 1, no Ocelli-Verify trailer. HEAD only adds a review record. Expected to be met by the closing verification commit, not scored |
| `git rev-list --all --objects` for F-270 trees `a9787d54`, `6f60ffff` and blob `9595ca62` | repository refs | now | 0 matches. `git cat-file -e` says present |

## Defects

### D1, nine completed stories are `reviewed` in run state, so the ledgers disagree and close-preflight refuses
**Where**: `.claude/scratch/S48-run.json` features F-248, F-249, F-250, F-263, F-265, F-274, F-275, F-279, F-280
**What**: run state is `reviewed` while `BACKLOG.md:400,401,404,405,435,436,437,450,454` say `done`, `CURRENT_SPRINT.md:16-27` says `done` under a header claiming the column is "hand-typed from run state", and f912e47f is their completion commit.
**Why it is wrong**: `/complete-feature` step 5 is `mark-feature F-XXX --state completed`, and close-sprint preflight 1 and 2 need every story `completed` or `carried`.
**Evidence**: `close-preflight S48` prints the nine IDs as neither completed nor carried.
**Smallest fix**: `python3 scripts/sprint_workflow.py mark-feature F-XXX --state completed` for each of the nine. Gitignored, so no new tree.

### D2, F-246's sprint differs between the backlog and the allocation
**Where**: `docs/sprints/BACKLOG.md:433`
**What**: the row says `S49`. `allocation.json` says `S48`, `SPRINT_PLAN.md:794` lists it in the S48 table, `CURRENT_SPRINT.md:12` lists it, and run state has it `carried` in S48. Every other carried story (F-202, F-241, F-242, F-245, F-247, F-270, F-273, F-277, F-278) keeps `S48` in the backlog.
**Why it is wrong**: close-sprint preflight 5 needs no drift, and `/sync-sprint S49` is the step that moves carried rows. No check catches this. `backlog_check.py` never compares the sprint cell, and `gen_sprint_plan.py --check` compares the plan with the allocation, though its messages say "BACKLOG.md".
**Evidence**: the comparison script reports F-246 as the only scheduled mismatch. Introduced in 57008d7d.
**Smallest fix**: set `BACKLOG.md:433`'s sprint cell back to `S48`.

### D3, F-242 and F-247 read `pending` though their code is integrated
**Where**: `docs/sprints/BACKLOG.md:389` (F-242) and `:434` (F-247)
**What**: the F-242 decoder, native and browser playback, the lazy MPEG-2 module and MONOCHROME2 are in the tree, and so is F-247's local half (`CURRENT_SPRINT.md:172-188`, `README.md:171-175`, `README.md:325-340`). The other integrated carried stories, F-202, F-241 and F-245, are `in-progress`.
**Why it is wrong**: BACKLOG is the source of truth for status, and `pending` tells S49 nothing has started.
**Smallest fix**: set both rows to `in-progress`.

### D4, CLAUDE.md "Current state" still counts nineteen known transfer syntaxes
**Where**: `CLAUDE.md:186-187` and `:199-200`
**What**: "covering all nineteen transfer syntaxes the codec registry knows" and "Seventeen of the nineteen known transfer syntaxes are available". After F-241, `crates/ocelli-codec/tests/registry.rs:568` has `KNOWN_SYNTAX_COUNT = 35` (on main it was 19), with sixteen video syntaxes that report `Capability::Stream`. The corpus covers 25 distinct syntaxes: all nineteen image ones and six video ones. `more.html:578` already says thirty-five.
**Why it is wrong**: a false sentence in a file every session reads. The earlier record's S7 named it and no later record closed it.
**Smallest fix**: "covering all nineteen image transfer syntaxes and six of the sixteen video ones", and "Seventeen of the thirty-five known transfer syntaxes are available, two are known and unregistered, and the sixteen video syntaxes report the stream capability". This needs the operator's edit.

### D5, CHANGELOG Unreleased omits the integrated user-visible work of the carried stories
**Where**: `CHANGELOG.md:7-779`, `## Unreleased`
**What**: this sprint's additions cover only the nine completed stories and F-282. There is no line for DICOM video playback (H.264 and HEVC in MP4 or MPEG-TS), local MPEG-2 playback, overlay planes and shutters drawn on the local route, or remote DICOMweb display through the browser decode and render workers. All four are in the tree and in `README.md:171-175` and `:318-345`. Main's README has none of them.
**Why it is wrong**: close-sprint preflight 8 says Unreleased must cover every user-visible change, and the merge to main ships these.
**Smallest fix**: four Added bullets, each stating the README's own limits and that the story is still in progress.

### D6, SPRINT_PLAN prose still places F-241, F-273 and F-278 in S47
**Where**: `docs/sprints/SPRINT_PLAN.md:116-117`, `:122`, `:693`, `:130-131`
**What**: `:116-117` says "F-235 and F-241 remain S47", which contradicts `:690`, edited this sprint to "F-235 completed in S47, F-241 moved to S48 at the S47 close". `:122` says F-273 is "slotted into S47" and `:693` says the filing "adds F-278 in S47", but both rows are in the S48 table (`:784`, `:780`). The wave table updated S49 to 10 stories and 40w this sprint but left S47 at 6 and 29 and S48 at 8 and 36. Three of S47's six wave stories (F-202, F-241, F-245) moved to S48.
**Why it is wrong**: one file now states both placements.
**Smallest fix**: add "moved to S48 at the S47 close" to the three sentences. Recompute or date the S47 and S48 wave rows.

### D7, build-targets.md still gives the decode record as 16,455 bytes in the present tense
**Where**: `docs/lld/build-targets.md:562`
**What**: under "Current baseline", it says "The decode module is 16,318 bytes under its unchanged 16,455 byte record." `ci/wasm-decode-size.json` records 2410896, and `:77-80` of the same file says so.
**Why it is wrong**: a false present-tense claim in a living LLD. The earlier record's D5 cited this paragraph, and it survived.
**Smallest fix**: date it ("At F-281's measurement on 2026-11-16, ...") or delete the sentence.

### D8, corpus.md still says the OpenJPH bump is undecided
**Where**: `docs/lld/corpus.md:79-81`
**What**: "the OpenJPH drift is still there, still reported, and still someone's deliberate decision to make". The operator ruled OpenJPH 0.33.0 this sprint (`scripts/corpus_synth.py:1416`, `.github/workflows/ci.yml:320`). The eight HTJ2K rows' file digests were re-recorded and their decode digests were unchanged. Only the 11ff810a commit message records this, and no LLD, AS_BUILT or CHANGELOG line does.
**Why it is wrong**: the sentence is false now, and the doc exists so a reader can tell a toolchain bump from a corrupted corpus. The earlier record's S5 was never closed.
**Smallest fix**: replace the sentence with one that records the S48 ruling, 0.31.0 to 0.33.0, eight file digests re-recorded, decode digests unchanged.

## Smells

### S1, F-270's reviewed decoder is reachable from no ref, and its carry reason does not say where it is
**Where**: `docs/sprints/CURRENT_SPRINT.md:193-194`. Branch `work/f-270-glm` at bcb40b67.
**What**: run state names the measured tree `a9787d54` and the candidate `6f60ffff`, which carry the `ritk-codecs` wavelet and dequantisation changes and the F-270 LLD. No ref reaches them, and `git rev-list --all --objects` finds neither tree nor the changed `wavelet.rs` blob `9595ca62`. `work/f-270-glm` is the design-approval commit and an ancestor of HEAD. `/private/tmp/ocelli-s48-f270` is gone. The only other copy is `staged.patch` in the untracked `../ocelli-durable/S48-durable-handoff-20261116/F-270/`. The F-277 reason names its pinned branch. F-270's says only "Its AC12 acceptance needs a quiet host". The 11ff810a message also lists F-270 as integrated, which the tree contradicts, but history is not a fix target.
**Failure mechanism**: the next `git gc` that prunes unreachable packed objects deletes the reviewed decoder, and S49 has no tracked pointer to it. This is the same hazard as final round 3's S1 for F-277, which was fixed by pinning.
**Smallest fix**: `git update-ref refs/heads/work/f-270-glm $(git commit-tree 6f60ffff -p bcb40b67 -m "F-270, pin the reviewed candidate")`. Then add one sentence to the F-270 reason: no F-270 code is in the S48 tree, and the reviewed candidate is on `work/f-270-glm`.

## Nitpicks

- **N1.** In the S48 table at `SPRINT_PLAN.md:779-785`, the `|---|` separator comes after five rows rather than under the header. `parse_plan` accepts this, but the table does not render as one. This sprint rewrote this table.
- **N2.** The LLD headers lag their content. `docs/lld/codecs.md:3-4` says "Last updated 2026-11-09" and lists no F-241 or F-242, yet this sprint added 2047 lines for them. `corpus.md` added the synthetic video cases section and still shows 2026-11-09. `benchmarks.md` gained F-241 text and shows 2026-11-11. Their `docs/lld/README.md` rows lag too. `build-targets.md` lists F-202, F-241 and F-242, so the convention is applied unevenly.
- **N3.** The counting rule at `BACKLOG.md:66-69` names F-285 as the unscheduled Phase 1 follow-up. It does not name F-286 or F-287, filed this sprint as P1 and M20 with no sprint.
- **N4.** The missing spaces in `CURRENT_SPRINT.md` that the earlier record's N1 listed ("all133", "all141", "passes92" and the rest) are still there.

## Verified clean

- Close-sprint 1: all ten carried stories (F-202, F-241, F-242, F-245, F-246, F-247, F-270, F-273, F-277, F-278) have a reason under `## Carried forward from S48`. Close-preflight raised no carry-reason line. Each reason was read. F-242's AC13 figures match `ci/wasm-video-size.json` (2943774, ceiling 3090962). F-202's "no accept path or gzip ceiling" matches `pin_and_size_check.py`'s arguments.
- Close-preflight's inventory equals the allocation, at 22 S48 stories. `grep -c '^| F-[0-9]' CURRENT_SPRINT.md` prints 22.
- Close-sprint 6 and 7: `.claude/handoffs/` holds only README.md, and `git worktree list` shows only the canonical tree.
- Every `done` row has a tracker row and an AS_BUILT entry (backlog_check). Twelve AS_BUILT entries were added, all for stories that are done. None claims a carried story complete. F-271, F-281 and F-282 were read in full, and their dated claims hold for their completion dates.
- No CHANGELOG line added this sprint describes a carried story as done.
- DEVIATIONS: D-34 and D-35 now say integrated and in progress, which matches the backlog. D-35's feature set matches the `crates/ocelli-wasm/Cargo.toml` comment. D-26 and D-31 differ only in whitespace.
- Size records: `ci/wasm-decode-size.json`'s delta 206661 equals 2410896 minus 2204235, so the earlier D3 is closed. `ci/wasm-mpeg2-size.json` says "First measurement, not a re-baseline". `pin_and_size_check.py:707-716` requires `pkg-video` and `pkg-mpeg2` when they are present, so the earlier S4 is closed.
- The corpus is 145 rows, 25 distinct syntaxes, all twelve video cases present, and every digest verified.
- The census is OK and the probe budget digests changed with their guards.

## Limitations and handoff

- `gate --sprint`, the sprint-scope review record, the sprint-profile verification and the HEAD verify trailer are in progress and not scored. `check-commit HEAD` fails because e358faa6 carries no trailer, which the closing verification commit has to supply.
- Not exercised: probes (`guard_probe.py`), any cargo, npm or browser suite, and the README, Use and More behaviour sentences, which belong to the viewer aspect. The CI workflow file was read only at line 320.
- Already recorded, not re-derived: everything closed by S48-final-round1 to round4, S48-completion-metadata passes 1 to 3 and S48-guard-message-pass-1.
- Next owner: the coordinator fixes D1 to D3 and D5 to D8, and S1. The operator edits CLAUDE.md for D4. A fresh pass then reviews the new tree.
