# S48 census review pass 3, tree 0210f936 to 4965fb86

Line numbers are in scripts/guards/catalogue.py at 4965fb86 unless another file is named. The worktree matches tree 4965fb86 (`git diff 4965fb86` is empty), and the two trees differ only in catalogue.py and the generated runbook.

## What I ran

- Census: OK, 1704 sites, 717 probes, 0 watched by nothing. `--check-runbook` exits 0.
- 18 new probes with `guard_probe.py --profile floor --only`, covering all six guards. Every one was red for its declared reason and every control was green: comparison not-object, declared-n and endpoint. Audit facts-elementary-pts, gold-decoder-command and facts-coded-grid. Fixture gold-object, part10-unreadable, needs-io and gold-plane-digest. RSS byte-total, no-sample, sample-clock and sampler-loop. Page-observe marker-clipped. Synth corpus-pictures, fixture-stream and corpus-container.
- Independent mutation harness (reviewer-pass3/harness.py, m2.py, s1.py). It copies tools/bench, scripts and the video fixtures outside the worktree, runs each probe's own invoke under a scrubbed env with a 30 s subprocess timeout, and imports the catalogue without writing bytecode. I reproduced 16 deletions, 13 of which the implementer also claimed. Each one turned only its own probe green, and the sibling probes stayed red:
  - rss 55 turns byte-total green. sampler-loop and sample-clock stay red.
  - rss 57 turns sample-clock green. byte-total stays red.
  - rss 78 (`!samples.length`) turns no-sample green.
  - comparison 139 turns declared-n green. state stays red.
  - comparison 150 turns state green.
  - comparison 117 leaves no-metrics non-red through a TypeError.
  - audit 81 turns gold-decoder-command green. gold-encoder-command stays red.
  - audit 49 turns facts-elementary-pts green. mpeg2-registration stays red.
  - audit 39 turns facts-coded-grid green.
  - fixture 126 turns gold-probe-frames green.
  - fixture 190's catch rethrowing leaves part10-unreadable non-red.
  - page 137 turns marker-clipped green. marker-outside stays red, so it reaches 129 only.
  - synth 262 turns fixture-stream green.
  - synth 163 turns corpus-container green.
  - fixture 53 and fixture 79 leave every probe red (S1 below).
- I hand-checked the marker-clipped geometry. A pan of 32 maps x to x + 32, so the box is columns 32 to 64 and rows 0 to 49, which is 32 by 49. The witness lands at column 80, which is relative column 48 and outside the box. The note is correct.
- Host isolation: the ffprobe probes patch the module-global `subprocess.run`, which is the call both readers make, so no host ffprobe runs. The RSS probes inject all four services, so ps, the inventory and `performance` are never touched. The page probes use a vm realm, and the comparison probes read only the tracked comparison_video.json inside the sandbox.
- Levels: all 31 new probes are level 1, none was removed, and every one has a control with no control_status. Spread: audit 8, fixture 8, synth 6, comparison 5, rss 3, page-observe 1.
- Budget: ci/guard-probe-budget.json is unchanged between the two trees.
- Prose: no em-dash and no semicolon in any limit, refuses or note of the six guards, or in the added comments. The runbook's added semicolons are pre-existing gate-command lists in renumbered rows.

## Pass 2 status

| ID | Status |
|---|---|
| D1 | Fixed. The five probes reach comparison_video.mjs 95, 117, 139, 150 and 158. The limit's split is true: the test drives 80, 92, 98, 110, 122, 130, 133 and 153, and the eight probes add 144 plus those five. That is 14 definition sites and 17 throws in total |
| D2 | Fixed. "Seven of their seventeen" is true: the tests reach 36, 45, 52, 68, 73, 78 and 86. The twelve probes reach 26, 45, 68 and 71 plus the eight. Their union is all 17 |
| D3 | Fixed for the seven listed (42, 88, 91, 105, 123, 126, 142). Every limit claim checks out against video_playback_fixture_test.mjs. One merged site is left (S1) |
| S1 | Fixed. Reproduced with the inventory guard deleted: sampler-loop exits 0 "accepted" in 0.2 s at 58 MB max RSS. The control no longer depends on tick count |
| S2 | Fixed. byte-total, sample-clock and no-sample each isolate one check. The rss test claims (omitted at 22, invalid value at 19, collected failure) are true |
| S3 | Fixed. marker-clipped reaches 137 and marker-outside reaches 129 only |
| S4 | Fixed. needs-io's control is `_VIDEO_FIXTURE_IO_HEALTHY`, which accepts |
| S5 | Fixed. Six patched-`run` probes. The remaining unwatched pair, 184 and 294, is named with the true reason |
| N1 | Fixed (64 by 64) |
| N2 | Fixed. The note now describes video_synth.py:77 |
| N3 | Fixed |
| N4 | Fixed. stop is gated on the first wait call |

## Smells

S1. The bench.video-fixture entry has two "unknown video workload" refusals that nothing drives: video_playback_fixture.mjs:53 (`videoFixtureLayout`) and :79 (`readVideoFixtureGold`). The limit (18872) does not name them, and the `command` probe's note (18667) implies they are covered.

The three sites refuse in the same template, so discover merges 39, 53 and 79 into one site, the runbook's row 719. That one site is watched by `bench.video-fixture.command`, which calls `videoFixtureCommand('uhd', ...)` and reaches 39 only. video_playback_fixture_test.mjs:56 also reaches 39 only.

Scenario, measured in a scratch copy: deleting the check at 53 or at 79 leaves every fixture probe red and every test green. A direct `readVideoFixtureGold(text, 'uhd')` would then crash on `definition[field]` and give no labelled refusal. `videoFixtureLayout('uhd')` would return a layout for a workload that does not exist. The note says "One site covers the command builder and the gold reader". That is true of the census merge and false as coverage, and it is the class of pass 2 S3.

Fix: add two level-1 probes, `videoFixtureLayout('uhd')` and `readVideoFixtureGold(JSON.stringify(labelledGold()), 'uhd')`, both against `_VIDEO_FIXTURE_COMMAND_HEALTHY` or `_VIDEO_FIXTURE_GOLD_HEALTHY`. Or name 53 and 79 in the limit as watched by nothing and correct the note.

## Nits

N1. 9309-9311: the `_VIDEO_COMPARISON_BROKEN` comment says deleting a check "turns the probe green or moves it to a different refusal". For no-metrics, the deletion moves the probe to `TypeError: parsed.metrics.map is not a function`, which is a crash and not a refusal. Suggested: "or turns it non-red".

N2. 19347-19390: the five `_video_comparison_probe(` calls sit at 8 spaces inside a 12-space probes tuple, and their `note=` continuation lines are indented to 28 spaces. The indentation does not match the surrounding entries. This is cosmetic only, since the strings are adjacent literals.

D 0 / S 1 / N 2
