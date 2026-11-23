# S48 census review pass 4, tree 6f7da223 to 6d421bb7

The worktree index is tree 6d421bb7 and `git diff` is empty, so the working tree matches. The two trees differ only in scripts/guards/catalogue.py and the generated runbook. Line numbers are catalogue.py at 6d421bb7 unless another file is named.

## What I ran

1. `guard_probe.py --profile floor --only` for bench.video-fixture.layout-workload, bench.video-fixture.gold-workload-unknown and bench.video-fixture.command. Each is red for "unknown video workload", and each control is green.
2. Mutation, in reviewer-pass4/{base,m53,m79}, with scripts, ci and tools/bench/src copied outside the worktree and each probe's own invoke run by reviewer-pass4/h.py under a scrubbed env with a 30 s timeout. The catalogue was imported from the worktree without writing bytecode.
   - base: all 15 bench.video-fixture probes are red for their declared reason, and both new controls exit 0.
   - m53 (the check at video_playback_fixture.mjs:52-54 deleted): layout-workload goes green, exiting 0 with "accepted". The other 14 stay red, command and gold-workload-unknown included.
   - m79 (the check at :78-80 deleted): gold-workload-unknown goes non-red. It refuses at :88 with "names a different workload", which is a refusal and not the crash pass 3 predicted, because the record's workload check fires before `definition[field]` is read. The other 14 stay red.
3. `guard_census.py` reports OK with 1704 sites, 719 probes (717 + 2) and 0 watched by nothing. `--check-runbook` exits 0. The site count is unchanged, which confirms that the console.error control adds no refusal site. The runbook adds rows 720 and 721, and the rest of its diff is renumbering. ci/guard-probe-budget.json is unchanged, and the floor ceiling (121.4 x 5 + 30 s) leaves ample room for two probes of about 3 s each.
4. Note and control text:
   - The command probe's new note (18684-18690) is accurate. The three functions refuse in the same words, the census merges them into one site, and each of the three probes drives its own function's refusal.
   - The layout-workload note cites :53, which is the throw line. The layout does name three files.
   - The gold-workload-unknown note cites :79, which is the throw line. "The record itself is the healthy hd one" is true, since `labelledGold()` is the hd record the healthy control reads.
   - `_VIDEO_FIXTURE_LAYOUT_HEALTHY` (9098-9104) checks `layout('hd').dicom` against `dicom/video_hd.dcm`, which matches :56.
   - The N1 comment (9321-9324) is correct as reworded.
5. Prose: the added lines have no em-dash. Every added semicolon sits inside JS source strings. The one runbook `+` line with a semicolon is a renumbered pre-existing test list (row 762).

## Smells

None.

## Nits

N1. The bench.video-fixture limit (around 18925-18940) still lists what "the probes here drive", and it does not name the two refusals added this pass: the layout's unknown workload and the gold reader's unknown workload. "Workload" in that list reads as the :88 different-workload refusal. This is an understatement and not a false claim, so it does not block. Suggested fix: add "the layout's and the gold reader's unknown-workload refusals" to the first sentence.

## Pass 3 status

| ID | Status |
|---|---|
| S1 | Fixed. Both sites now have a probe, and each deletion moves only its own probe off red |
| N1 | Fixed |
| N2 | Declined as cosmetic. I accept that, since adjacent literals make the indentation inert |

Nothing else in pass 3's scope remains open.

D 0 / S 0 / N 1
