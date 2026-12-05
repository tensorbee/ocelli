# S49 sync-sprint review, pass 3

**Reviewed**: uncommitted working-tree diff on `sprint/s49` against HEAD `5d63eb6c590e1a2a787d953c85528ada0321e7ba` (tag `s48`), `git diff | git hash-object --stdin` = `2268ea8e7fc9422e3adbaf3eb7008972b8eb9683`. Bounded to the GLM fix round for pass 2's three nitpicks in `examples/folder-viewer/src/more.html` and `docs/sprints/SPRINT_PLAN.md`. Nothing staged. Untracked `.claude/reviews/S49-sync-sprint-pass-1.md` and `-pass-2.md` are prior records and are not reviewed material.
**Author / reviewer**: fix round written by GLM. Reviewed by an independent Claude subagent that wrote none of it and wrote neither prior pass.
**Result**: 0 defects, 0 smells, 1 nitpick

## Acceptance challenged

- Each of pass 2's N1, N2 and N3 replayed against the current files and against its source, not against the fix round's description.
- The F-263 and F-265 delivery cells' new S49 lines checked against BACKLOG rows for F-283, F-284 and F-288 (title, sprint) and against the remainder each cell's own status text names.
- The M20 paragraph of SPRINT_PLAN read whole after the deletion, to confirm every move the deleted sentence made is still stated.
- Every hunk in both files compared against the hunks pass 2 described, so that the fix round changed nothing else.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `git diff --numstat` | working tree | now | BACKLOG 10/10, allocation 10/10, SPRINT_PLAN 22/22, more.html 10/10. BACKLOG and allocation unchanged from pass 2 |
| `git diff -U0` of more.html | working tree | now | hunks at 155, 157, 159, 162, 177, 183, 184, 191, 219, 220. Pass 2 described 157, 159, 177, 183, 184, 191, 219, 220, so 155 and 162 are the N3 additions and nothing else is new |
| `git diff -U0` of SPRINT_PLAN | working tree | now | hunks at 117, 122, 131 to 132, 685, 689, 691 to 694, the S48 and S49 goal and table lines. Pass 2's 692 to 695 now sit at 691 to 694, a shift of exactly the one deleted line |
| `sed -n 683,696p` of SPRINT_PLAN, and the same range at HEAD | working tree, HEAD | now | the "ten stories carried from S48" sentence is gone. F-241 and F-242 (689), F-270 (691), F-278 and F-277 (693, 694) moves remain stated, F-273's at line 122, and "S47, S48 and S49" at 692 |
| `grep -n -E '^\| *F-(283\|284\|288) ' docs/sprints/BACKLOG.md` | working tree | now | 453 F-283 S49 "Rotation, advanced magnify, slice intersection and overlay grid controls", 454 F-284 S49 "Annotation eraser, sculptor and visible undo and redo", 457 F-288 S49 "Measured cornerstone comparison of ECG waveform viewing" |
| `python3 scripts/prose_check.py` | working tree | now | exit 0, "voice rules clean over 1985 file(s)" |
| `python3 scripts/backlog_check.py` | working tree | now | exit 0, "311 F-IDs, 206 done" |
| `python3 scripts/gen_sprint_plan.py --check` | working tree | now | exit 0, "275 planned F-IDs ... 21 milestone summary line(s) and 80 goal line(s) match" |
| `python3 scripts/deviation_check.py` | working tree | now | exit 0, "35 deviations declared" |
| `cargo test -q -p ocelli-folder-viewer --test preview` | working tree | now | 163 passed, 0 failed |

## Pass 2 nitpicks replayed

| Finding | Where now | Status |
|---------|-----------|--------|
| N1 S48 row names no overlay drawing as delivered | `more.html:219` | closed. Now "and the overlay remote half was carried to S49", consistent with `:159` "S48: F-247 local<br>S49: F-247 remote half" and the s48 carried section's F-247 wording. The S48 F-ID list is unchanged and still lists only the twelve done stories |
| N2 redundant sentence in the M20 paragraph | `SPRINT_PLAN.md:689` to `:695` | closed. Deleted, and every move it made is restated by the paragraph's own clauses or line 122 |
| N3 F-263 and F-265 cells name no owner for their remainders | `more.html:155`, `:162` | closed. F-263 gains "S49: F-283, F-284", which together cover rotation, magnify, slice intersection, overlay grid, eraser, sculptor and visible undo, the exact remainder the cell lists. F-265 gains "S49: F-288", the measured cornerstone comparison the cell calls pending. Form matches the F-247 cell |

## Defects

None.

## Smells

None.

## Nitpicks

- N1, `examples/folder-viewer/src/more.html:219`: "the worker decode, video, MPEG-2, DICOMweb performance, interpolation and the overlay remote half was carried to S49" has a compound subject with a singular verb. The verb was already "was" before the fix round, which only changed the last item. "were carried" would read correctly.

## Verified clean

- All three pass 2 nitpicks closed against their sources.
- No hunk in more.html or SPRINT_PLAN.md beyond those pass 2 described plus the two N3 cells and the N2 deletion. BACKLOG.md and allocation.json unchanged.
- prose_check, backlog_check, gen_sprint_plan --check, deviation_check and the preview test all green.

## Limitations and handoff

- CURRENT_SPRINT.md was not re-audited, since the fix round did not touch it and pass 2 audited it.
- No gate or browser run. This is a clean bounded pass over the sync-sprint material, not sprint readiness, and it records no `record-sprint-review` entry. The one nitpick does not block.
