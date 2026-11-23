# S49 sync-sprint review, pass 2

**Reviewed**: uncommitted working-tree diff on `sprint/s49` against HEAD `5d63eb6c590e1a2a787d953c85528ada0321e7ba` (tag `s48`), `git diff | git hash-object --stdin` = `384e7dab43356342bbc6983e88e7b707ea4a4368`. Paths: `docs/sprints/BACKLOG.md`, `docs/sprints/CURRENT_SPRINT.md`, `docs/sprints/SPRINT_PLAN.md`, `docs/sprints/allocation.json`, `examples/folder-viewer/src/more.html`. Nothing staged. Untracked `.claude/reviews/S49-sync-sprint-pass-1.md` is the prior record and is not reviewed material.
**Author / reviewer**: sync diff and the pass 1 fix round written by GLM. Reviewed by an independent Claude subagent that wrote none of it and did not write pass 1.
**Result**: 0 defects, 0 smells, 3 nitpicks

## Acceptance challenged

- Every pass 1 finding (D1 to D6, S1, N1 to N4) replayed against the current files rather than against the fix round's description.
- The wave table recomputed from allocation.json `weeks` for the wave set (F-202 to F-205, F-245 to F-265, F-283, F-284, F-288, excluding the F-266 onward follow-ups the prose places outside the wave estimates). A table that only moved story counts, or that kept S48's 58, would be rejected: S48 is F-248 3, F-249 4, F-250 2, F-263 6, F-265 6 = 5 stories, 21w, and S49 is the previous 10 and 40w plus F-202 6, F-241 12, F-242 8, F-245 4, F-246 3, F-247 4 = 16 stories, 77w. Both rows read exactly that, and HEAD's 11 and 58 equals 5 and 21 plus the six carries, so the sums are internally consistent.
- More page: every `S48` and `S49` occurrence enumerated by script and each delivery cell checked against BACKLOG status and the s48 carried section, so that no row places a carried story's delivery in S48. Compared with the S47-close precedent `0f6e4558`, which moved delivery cells to the next sprint, wrote the closed row as "Closed. ... delivered" with only done F-IDs, and appended the carried F-IDs to the next row.
- CURRENT_SPRINT's F-265 bullet against AS_BUILT's F-265 notes and the plan's `## Operator decision on completion, 2026-11-23`.
- F-202's AC11 clause against `git show s48:docs/sprints/CURRENT_SPRINT.md` lines 160 to 162.
- F-242's two quotes against `.claude/plans/F-242-design.md:91` and `:176`.
- The D5 replacement clause derived independently from PS3.3 C.7.6.2.1.1.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| recursive semantic diff of `git show HEAD:docs/sprints/allocation.json` against the working file | HEAD 5d63eb6c, working tree | now | exactly 10 `sprint S48 -> S49` diffs, F-202, F-241, F-242, F-245, F-246, F-247, F-270, F-273, F-277, F-278, nothing else |
| `git diff --numstat` | working tree | now | BACKLOG 10/10, allocation 10/10, so the fix round did not touch either |
| allocation `weeks` for every S48 and S49 story | working tree | now | wave sums as above, S48 5 and 21, S49 16 and 77 |
| status column of all 20 CURRENT_SPRINT rows against BACKLOG's status cell | working tree | now | all 20 equal |
| `python3 scripts/prose_check.py` | working tree | now | exit 0, "voice rules clean over 1985 file(s)" |
| `python3 scripts/backlog_check.py` | working tree | now | exit 0, "311 F-IDs, 206 done" |
| `python3 scripts/deviation_check.py` | working tree | now | exit 0, "35 deviations declared" |
| `python3 scripts/gen_sprint_plan.py --check` | working tree | now | exit 0, "275 planned F-IDs ... 21 milestone summary line(s) and 80 goal line(s) match" |
| `git show 0f6e4558 --word-diff=plain -- examples/folder-viewer/src/more.html` | precedent commit | now | the pattern described above |
| `git show s48:docs/sprints/CURRENT_SPRINT.md` `## Carried forward from S48` | tag s48 | now | F-247 "only the remote half is carried. The local half is integrated" |
| BACKLOG status for F-248, F-249, F-250, F-263, F-265, F-271, F-274, F-275, F-279, F-280, F-281, F-282 | working tree | now | all `done` |
| `sed -n 2271,2278p .claude/plans/F-265-design.md`, AS_BUILT F-265 notes | working tree | now | remote-route rows depend on F-202 and F-245 and are verified again when they land in S49, AS_BUILT names them AC22, AC23, AC27, AC28 |
| `grep -n -F` for both F-242 quotes | `.claude/plans/F-242-design.md` | now | line 91 and line 176, each quote a verbatim prefix of its sentence or cell |
| `grep -n -E '\bS4[89]\b' README.md use.html` | working tree | now | no match |
| `cargo test -p ocelli-folder-viewer --test preview` | coordinator | prior receipt, taken as given | 163 passed |

## Pass 1 findings replayed

| Finding | Where now | Status |
|---------|-----------|--------|
| D1 wave table | `SPRINT_PLAN.md:131`, `:132` | closed. S48 `Metadata browsing and comparison, histogram, ROI tools and ECG | 5 | 21`, S49 names the carried work with `16 | 77`, both recomputed above |
| D2 "moved again" | `SPRINT_PLAN.md:692` to `:695` | closed. F-270 and F-277 now read "moved to S49 at the S48 close" with no "again". "again" remains only for F-241, F-273 and F-278, which did move at the S47 close |
| D3 More page | `more.html:157`, `:159`, `:177`, `:183`, `:184`, `:191`, `:219`, `:220` | closed. F-246, F-202, F-241, F-242, F-277 cells read S49. F-245 reads "S47: F-245, AC8 in S49". F-247 reads "S48: F-247 local<br>S49: F-247 remote half", true against the s48 carried section. The S48 row is "Closed" and lists only the twelve done F-IDs. The S49 row lists the ten carries plus F-283, F-284, F-288 |
| D4 F-288 among the ten | `CURRENT_SPRINT.md:35` | closed. The list ends at "with F-278 behind it" and names exactly ten |
| D5 PixelSpacing consequence | `CURRENT_SPRINT.md:61` | closed. With Δj taken from PixelSpacing[1], the offset along the column cosine is PixelSpacing[1]·j instead of PixelSpacing[0]·j, a scale by their ratio that vanishes when they are equal, which is what the clause now says |
| D6 Status column source | `CURRENT_SPRINT.md:31` | closed. "hand-typed from BACKLOG status at sync", and all 20 cells equal BACKLOG |
| S1 F-265 re-verification | `CURRENT_SPRINT.md:54` | closed. The four rows match AS_BUILT, and the re-verification on landing and the 2026-11-23 date match the plan's completion decision |
| N1 table order | `SPRINT_PLAN.md:694` | closed, "S47, S48 and S49" |
| N2 F-202 AC11 | `CURRENT_SPRINT.md:41` | closed. The clause is the s48 carried section's wording |
| N3 F-242 paraphrase | `CURRENT_SPRINT.md:61` | closed. Both quotes are verbatim prefixes of plan lines 91 and 176 |
| N4 S49 schedule omits F-283, F-284, F-288 | `more.html:220` | closed |

## Defects

None.

## Smells

None.

## Nitpicks

- N1, `examples/folder-viewer/src/more.html:219`: the closed S48 row says "the worker decode, video, MPEG-2, DICOMweb performance, interpolation and overlay work was carried to S49" and names nothing as integrated from those stories, while `:159` correctly gives "S48: F-247 local" and the s48 carried section says F-247's local half, F-202's remote display, F-241's video and F-242's decoder are integrated. Not false, since each story did carry, but a reader of the schedule alone would conclude no overlay drawing shipped in S48. The S47 precedent wrote "were integrated with their performance measurement carried". Smallest fix: "and the overlay remote half" in place of "and overlay".
- N2, `docs/sprints/SPRINT_PLAN.md:691`: the inserted sentence "The ten stories carried from S48, ..., moved to S49 at the S48 close, ..." sits in the M20 paragraph and becomes the antecedent of "Those exception rows appear under M21", but F-202, F-245, F-246 and F-247 are M21 stories rather than M20 exceptions, and every M20 move in it is restated in the same paragraph's own clauses for F-241, F-242, F-270, F-273 (line 122), F-277 and F-278. Deleting the sentence loses nothing the paragraph does not already say.
- N3, pre-existing on HEAD and not caused by this diff: `more.html:155` "S48: F-263" lists rotation, the lens, slice intersection, overlay grid, eraser, sculptor and visible undo as still needing controls, and `:162` "S48: F-265" says the measured cornerstone comparison is pending. Those remainders are owned by S49's F-283, F-284 and F-288, and neither delivery cell names them. Adding "S49: F-283, F-284" and "S49: F-288" lines would match the F-247 cell's form.

## Verified clean

- allocation.json and BACKLOG.md unchanged by the fix round and still exactly the ten sprint moves.
- SPRINT_PLAN: the wave table, both "again" corrections, the S47, S48 and S49 ordering, the M20 summary line and every S48 and S49 table and goal line (generator check exit 0). Line 116's and line 122's "again to S49" claims for F-241 and F-273 and "F-242 moved to S49" are true against allocation history recorded in pass 1.
- CURRENT_SPRINT: the 20-row table against BACKLOG on every status cell, the ten-story list, the F-202 AC11 clause, the F-265 AC22, AC23, AC27, AC28 bullet, the D5 clause against C.7.6.2.1.1, the D6 sentence, both F-242 quotes.
- more.html: all 28 S48 and S49 occurrences. No delivery cell or schedule row now places a carried story's delivery in S48. Every F-ID in the closed S48 row's list is `done`, and the S49 row's list is exactly the 20 CURRENT_SPRINT F-IDs.
- prose_check, backlog_check, deviation_check and gen_sprint_plan --check all exit 0. README.md and use.html carry no S48 or S49 reference.

## Limitations and handoff

- No build, gate or browser run, per instruction. The preview test count is the coordinator's receipt and was not re-run.
- The More page's prose rows other than their delivery cells were not re-audited against the tree, since the fix round changed only delivery cells and the two schedule rows.
- This is a clean bounded pass over the sync-sprint material. It is not sprint readiness and records no `record-sprint-review` entry. The three nitpicks do not block.
