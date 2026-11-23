# S49 sync-sprint review, pass 1

**Reviewed**: uncommitted working-tree diff on `sprint/s49` against HEAD `5d63eb6c590e1a2a787d953c85528ada0321e7ba` (tag `s48`), `git diff | git hash-object --stdin` = `4ba256d7722180b7b712cf0578e8f0ebc75185fe`. Paths: `docs/sprints/CURRENT_SPRINT.md`, `docs/sprints/allocation.json`, `docs/sprints/BACKLOG.md`, `docs/sprints/SPRINT_PLAN.md`. Nothing staged.
**Author / reviewer**: diff written by GLM. Reviewed by an independent Claude subagent that wrote none of it. Self-review by GLM, if any, is not counted here.
**Result**: 6 defects, 1 smell, 4 nitpicks

## Acceptance challenged

- The ten carried F-IDs move and nothing else does. A diff that also touched an estimate, a status or a dependency cell would be rejected by the semantic diff and the cell-level comparison below.
- The generator and the prose agree. `gen_sprint_plan.py --check` covers tables, goal lines and milestone summary lines but not the wave table or free prose, so those were checked by hand against allocation history.
- Every "What is carried in" bullet was traced to the s48 tag's `## Carried forward from S48`, the seven plans' `## Carried to S49, 2026-11-23` sections, AS_BUILT's S48 entries, the two pinned branches and `.claude/scratch/S48-run.json`.
- The S47-close precedent, commit `0f6e4558`, was used as the reference for what a sprint-opening move touches. It changed five files, `examples/folder-viewer/src/more.html` included.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| Python recursive diff of `git show HEAD:docs/sprints/allocation.json` against the working file | HEAD 5d63eb6c, working tree | now | exactly 10 `DIFF .../sprint 'S48' -> 'S49'`, for F-202, F-241, F-242, F-245, F-246, F-247, F-270, F-273, F-277, F-278. No other key, length or value change |
| `git diff -U0 docs/sprints/BACKLOG.md`, each removed row with `| S48 |` replaced by `| S49 |` compared with the added row | same | now | 10 removed, 10 added, all 10 equal, no non-row line changed |
| `python3 scripts/gen_sprint_plan.py --check` | working tree | now | exit 0, "275 planned F-IDs ... 21 milestone summary line(s) and 80 goal line(s) match" |
| `python3 scripts/prose_check.py` | working tree | now | exit 0, "voice rules clean over 1985 file(s)" |
| `python3 scripts/backlog_check.py` | working tree | now | exit 0, "311 F-IDs, 206 done" |
| `python3 scripts/deviation_check.py` | working tree | now | exit 0, "35 deviations declared" |
| `python3 scripts/sprint_workflow.py status` | `.claude` sprint state | now | exit 0, sprint S49 phase design, 20 rows, all `pending`, same F-ID set as the CURRENT_SPRINT table |
| `grep -c '^| F-[0-9]' docs/sprints/CURRENT_SPRINT.md` | working tree | now | 20 |
| BACKLOG row fields for the 20 F-IDs | working tree | now | epic ref, sprint S49, layer, est and status match every CURRENT_SPRINT row. Titles match, shortened at the colon as the S48 table did |
| allocation history of F-270 and F-277 `sprint` over 25 commits | `git show <c>:docs/sprints/allocation.json` | now | F-270 is `S48` from its first appearance at `d34d9baf`, F-277 `S48` from `191ae70f`. Neither ever moved before this diff |
| `git log -L` over the SPRINT_PLAN wave table | history | now | `a34319a2` (S48 close) rewrote S47 to `3 | 7` and S48 to `11 | 58`, so the table tracks where wave stories are allocated |
| `git log --oneline -2 work/f-277-instrument work/f-270-candidate` | refs | now | `ef121851`, `6af84f0d`, `9abe766f`, `1141f48b`, matching the scratch pins |
| scratch keys `S48-final-sprint-gate`, `measurement_deferral`, `operator_rulings_20261123`, `F-270-candidate-pin`, `F-277-instrument-pin` | `.claude/scratch/S48-run.json` | now | match the corners.mjs, deferral, F-288, F-248 AC19, F-265 AC24 and branch claims |
| `git branch -r --contains 5d63eb6c` | refs | now | `origin/main`, so the push F-265 AC24 waits on happened |
| `grep -n -A12 ignores eslint.config.js`, `.gitignore:94` | working tree | now | `.claude/scratch/` is ignored by git and absent from the ESLint ignores, as the open-item bullet says |
| `grep -n -E 'S4[89]' examples/folder-viewer/src/more.html` | working tree | now | delivery cells and schedule rows still place the carried stories in S48, see D3 |

## Defects

### D1, the wave table still places six carried wave stories in S48
**Where**: `docs/sprints/SPRINT_PLAN.md:131` and `:132`
**What**: S48 reads "Worker decode and owned frame render, one showcase viewer, DICOM video and MPEG-2 playback, ... overlays, interpolation ... | 11 | 58" and S49 reads "| 10 | 40". F-202, F-241, F-242, F-245, F-246 and F-247 (6w, 12w, 8w, 4w, 3w, 4w) are wave stories and now sit in S49.
**Why it is wrong**: the S48 close `a34319a2` set this table to where the wave stories are allocated (S47 became `3 | 7` once its carries left). Recomputing from the allocation gives S48 `5 | 21` (F-248, F-249, F-250, F-263, F-265) and S49 `16 | 77`. The rows are neither true nor dated.
**Evidence**: sums from BACKLOG est cells, history from `git log -L` above.
**Scope and regression**: present on the working tree only. Smallest fix: S48 to the five stories it delivered with `5 | 21` and its outcome text trimmed to metadata, histogram, ROI tools and ECG, S49 to `16 | 77` with the carried worker decode, video, MPEG-2, DICOMweb, interpolation and overlay work named. The implementer should recompute rather than copy these sums.

### D2, "moved again" for two stories that never moved before
**Where**: `docs/sprints/SPRINT_PLAN.md:691` ("F-270 moved again to S49 at the S48 close") and `:694` ("F-277 moved again to S49 at the S48 close")
**What**: "again" asserts an earlier move. F-270 was filed into S48 and F-277 was filed into S48, and both stayed there until this diff.
**Why it is wrong**: a false claim in prose. The same sentence family correctly writes "again" only for F-241, F-273 and F-278, which did move at the S47 close.
**Evidence**: allocation history above.
**Scope and regression**: smallest fix is deleting "again" in both places.

### D3, the More page was not moved with the schedule
**Where**: `examples/folder-viewer/src/more.html:157` (F-246 "S48"), `:177` (F-245 "AC8 in S48"), `:183` (F-202 "S48"), `:184` (F-241 and F-242 "S48"), `:191` (F-277 "S48"), `:219` (S48 schedule row lists F-202, F-241, F-242, F-245, F-246, F-247, F-270, F-273, F-277, F-278 as S48's scheduled work), `:220` (S49 row lists none of them)
**What**: the page's delivery cells and its ordered-waves schedule still place the carried work in S48. `:159` F-247 "S48" is defensible for the local half, but its remote half is now S49.
**Why it is wrong**: microscope section 3 keeps `more.html` in scope whenever the diff touches what it describes, and the S47-close precedent `0f6e4558` moved exactly these cells and rows in the same commit as the allocation. The user memory "User docs always current" asks the same.
**Evidence**: grep above, `git show 0f6e4558 -- examples/folder-viewer/src/more.html`.
**Scope and regression**: a reader of the More page is told the video, worker decode and DICOMweb performance work is scheduled in a closed sprint. Smallest fix: the delivery cells to S49 (F-245 to "S47: F-245, AC8 in S49", F-247 to show the remote half in S49), the S48 row rewritten to what closed with its done F-IDs, the S49 row to name the carried work and list the ten carried F-IDs.

### D4, F-288 is listed among "the ten stories carried from S48"
**Where**: `docs/sprints/CURRENT_SPRINT.md:35`
**What**: "Beside them sit the ten stories carried from S48: the open rows of F-202, ..., the operator-held F-273 with F-278 behind it, and F-288 finishing F-265's owed comparison." The colon list names eleven stories and the eleventh, F-288, is not a carry. It is a new S49 story, already named earlier in the same paragraph as "the measured cornerstone comparison of ECG waveform viewing".
**Why it is wrong**: false prose. allocation.json moved ten stories and F-288 is not among them.
**Evidence**: semantic allocation diff above.
**Scope and regression**: smallest fix is ending the list at "with F-278 behind it."

### D5, the PixelSpacing mechanism in the defect-class section is wrong
**Where**: `docs/sprints/CURRENT_SPRINT.md:60`
**What**: "scaling the column direction with PixelSpacing[1] instead of PixelSpacing[0], which puts the cursor or overlay one row off".
**Why it is wrong**: under PS3.3 C.7.6.2.1.1 a pixel at row j and column i lands at IPP + X·Δi·i + Y·Δj·j, with Y the column direction cosine and Δj = PixelSpacing[0]. Using PixelSpacing[1] for Δj gives an error of (PixelSpacing[1] − PixelSpacing[0])·j along Y. That is zero on square pixels and grows with the row index, a stretch rather than a constant one-row offset. The section's job is to tell an implementer what the wrong pixel looks like, and a reviewer hunting a constant row shift on a square-pixel fixture would see nothing.
**Evidence**: derived from the cited section. The rule itself matches CLAUDE.md and `microscope.md` section 1, and only the consequence is wrong.
**Scope and regression**: smallest fix: "which stretches positions along the column direction by the ratio of the two spacings on non-square pixels, and is invisible on square ones".

### D6, the Status column is not typed from run state
**Where**: `docs/sprints/CURRENT_SPRINT.md:31`
**What**: "The Status column is hand-typed from run state at sync". Run state, just initialised, reports all twenty `pending`. The column shows seven `in-progress` (F-202, F-241, F-242, F-245, F-247, F-270, F-277), which match BACKLOG, not run state.
**Why it is wrong**: false prose. The sentence is inherited verbatim from the S48 opening, where it was false the same way. Inheriting it does not make it true.
**Evidence**: `sprint_workflow.py status` output against the table.
**Scope and regression**: smallest fix: "hand-typed from BACKLOG status at sync".

## Smells

### S1, the F-265 remote-row re-verification is not carried in
**Where**: `docs/sprints/CURRENT_SPRINT.md:51` to `:54`
**What**: the section carries F-248 AC19, F-265 AC24, F-265 AC26 and the F-263 rows, but not the operator ruling of 2026-11-23 that F-265's remote-dependent rows "rest on F-202 and F-245 and re-verify them when those land in S49" (`operator_rulings_20261123`, AS_BUILT line 6391: AC22, AC23, AC27, AC28).
**Failure mechanism**: F-202 and F-245 can be completed this sprint with no ledger in this file saying four F-265 rows must be re-run on their landing. That obligation then exists only in AS_BUILT and scratch, which no S49 story reads at completion.
**Smallest fix**: one bullet, "**F-265 AC22, AC23, AC27 and AC28** rest on F-202's and F-245's remote route and are re-verified when those land, by operator ruling of 2026-11-23."

## Nitpicks

- N1, `docs/sprints/SPRINT_PLAN.md:692` "in the S47, S49 and S48 tables" reads out of order. "S47, S48 and S49" is clearer.
- N2, `docs/sprints/CURRENT_SPRINT.md:41` lists F-202's open rows from the s48 carried section. The same source also says AC11's size record lacks its accept path, gzip ceiling and history chain, which the bullet leaves out.
- N3, `docs/sprints/CURRENT_SPRINT.md:60` "F-242's governing rule" is a fair paraphrase of the plan's refusals-by-name and last-good-frame rows (`.claude/plans/F-242-design.md:91`, `:149`, `:176`), but the plan never uses that phrase.
- N4, pre-existing on main and not caused by this diff: the More page's S49 schedule row (`more.html:220`) also omits F-283, F-284 and F-288. It is worth fixing together with D3.

## Verified clean

- allocation.json: exactly the ten `sprint` fields changed, S48 to S49, nothing else, checked by recursive semantic diff.
- BACKLOG.md: exactly the ten sprint cells changed. Every other byte of each row is identical and no non-row line changed. The remaining S48 rows are all `done`.
- SPRINT_PLAN.md: the S48 and S49 tables, goal lines and milestone summary lines agree with the allocation (`gen_sprint_plan.py --check` exit 0). The new M20 summary line `_S45 to S49, 54 stories, 158 engineer-weeks._` is generator-checked. Every "moved to S48 at the S47 close and again to S49" claim for F-241, F-273 and F-278 is true against allocation history. "F-242 moved to S49 at the S48 close" is true.
- CURRENT_SPRINT.md table: 20 rows, the same set as `sprint_workflow.py status`, with epic ref, layer, est and status matching BACKLOG.
- Milestone line: S49 stories are M21 and M20 in the allocation, as written.
- Carried bullets F-202, F-241, F-242, F-245, F-246, F-247, F-270, F-273, F-277 and F-278 each match the s48 tag's carried section and the plan sections. Where a bullet says "The sources name no first S49 task", the plans and carried section do name none for F-202, F-241 and F-245. The F-242 first task and the F-246 baseline-first task are sourced. The branch names and the F-277 deferral match the pins and `measurement_deferral`.
- F-248 AC19, F-265 AC24 and AC26, F-263's four rows to F-283, the corners.mjs timeout (key `S48-final-sprint-gate`, run 1 fail and run 2 pass alone) and the ESLint open item (`S48-guard-message-pass-1.md` N1, `eslint.config.js:207`, `.gitignore:94`) are all true against their sources.
- Defect class: the rules it cites match CLAUDE.md and microscope section 1 (PixelSpacing[0] on the column cosine, spacing from projected IPP and never from a tag). Apart from D5's consequence clause, it is specific to this sprint's stories and not generic.
- "What done means" is carried from S48 unchanged. Each clause is still true: F-245's AC8 was recorded as an observation in S47 (`4468b07c`), and F-241's viewer, corpus and bench obligation stands.
- No count in prose sits beside a command that prints it. Line 31 gives the command with no number. "ten" at lines 35 and SPRINT_PLAN:689 stands alone, and D4 covers what is wrong with line 35's list.
- prose_check, backlog_check and deviation_check all exit 0.

## Limitations and handoff

- No build, gate or browser run, per instruction. `README.md` and `use.html` carry no S48 or S49 reference and were otherwise not audited.
- When the S48 close push happened was not established beyond `origin/main` containing `5d63eb6c`, whose commit date is 2026-11-23.
- `SPRINT_TRACKER.md` holds only completed rows and needs no move.
- Next owner: GLM remediates D1 to D6 and S1, including the `more.html` edit, and then a fresh independent pass 2 reviews the changed material.
