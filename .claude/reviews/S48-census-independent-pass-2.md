# S48 census review pass 2, tree 6e335506 to 0210f936

Line numbers are in scripts/guards/catalogue.py at 0210f936 unless another file is named.

## What I ran

- Census: OK, 1704 sites, 686 probes, 0 watched by nothing. `--check-runbook` exits 0.
- 15 new probes with `guard_probe.py --profile floor --only`. All went red for their reason and all controls went green: the six page-observe vm probes, rss sampler-loop, the three video-page probes, fixture needs-io and no-stream, metrics cine-presentation-row, and the two video-synth depth probes.
- I traced each guard deletion by hand. Every new probe goes non-green for a different reason when its guard line is removed, so none passes vacuously.
- I mutated a scratch copy of video_playback_rss.mjs to test the sampler loop (see S1).
- Every new probe passes injected services or a vm realm. None reaches host env, disk or subprocess. The D1 fix holds: comparison_run.mjs:762 takes `options.environment || process.env`, and `{}` is truthy.
- Levels: every in-memory video probe is level 1, and corpus.video-row-missing and corpus.video-category-disagrees are level 3. The runbook rows agree (rows 472, 720 and 726 checked).
- Budget, compared key by key against 6e335506: 269 leaves, 0 values changed. Only bench.tier-startup moved, and the top level is now sorted.
- Prose: no em-dash and no prose semicolon in the added lines.

## Pass 1 status

| ID | Status |
|---|---|
| D1 | Fixed |
| D2 | Fixed. Every named test and refusal checked against test_video_synth.py:100-166 |
| D3 | The extraction-loop and controls claim is fixed, but the rewrite adds a new false claim (D2 below) |
| D4 | Fixed. Six probes added. One merged site is left (S3) |
| D5 | The limit is corrected, but its reason is false and residue is left (S2). The new probe has a runaway failure mode (S1) |
| D6 | The runtime half is fixed. The definition half is a new false claim (D1 below) |
| D7 | Fixed |
| S1 | Fixed (one nit on a note, N2) |
| S2 | Fixed. Runner reason now stated. page, rss and page-observe are probed |
| S3 | Fixed |
| S4 | Fixed |
| S5 | Fixed for the listed sites. More sites of the same class exist (D3 below) |
| N1 | Fixed |
| N2 | Fixed |
| N3 | Fixed (grammar nit, N3 below) |
| N4 | Fixed |
| N5 | Fixed |

## Defects

D1. The bench.video-comparison limit claims all fourteen definition refusals are covered, and five are driven by nothing (18810).

The limit says the three probes and comparison_video_test.mjs "drive the same refusals". The test's mutation loop (comparison_video_test.mjs:40-80) covers unit, mirror, workload rule, extra metric, unavailable-without-reason, sides, not-JSON and workload label. The probes add not-json, metric-unit and the metric workload label. No probe or test drives these five in comparison_video.mjs:
- 95 "is not an object"
- 117 "carries no metrics array"
- 139 "declared N must be a whole count"
- 150 "state must be one of"
- 158 "endpoint is missing"

The similar asserts in comparison_test.mjs:1429-1459 target `loadComparison`, not `loadVideoComparison`.

Scenario: delete any of those five checks and every gate stays green, while the census entry reads as covered.

Fix: probe them at level 1. They are pure `loadVideoComparison` calls over the tracked JSON. Or name them in the limit as watched by nothing.

D2. The video-corpus-audit limit says GoldProvenance and ClosedNativeFacts "cover the two validators" (14158). Eight validator refusals are driven by nothing.

What drives what:
- Tests: test_video_corpus.py:223-260 reaches video_corpus_audit.py:36, 45, 52, 68, 73, 78 and 86.
- Probes: 26, 45, 68 and 71.
- Driven by nothing:
  - `validate_native` 39 (coded grid), 42 (presentation table), 49 (fabricated elementary PTS), 54 (random access), 58 (MPEG-2 registration) and 60 (codec configuration).
  - `validate_gold` 76 (encoder command) and 81 (native-depth decoder command).

These are pure functions that the existing level-1 probes already call, so the floor can reach all eight.

Fix: probe them, or correct the sentence and name the eight.

D3. The rewritten bench.video-fixture limit implies that the probes cover every refusal that is not on disk (18445). Seven pure refusals have no probe or test and are not named.

The limit says the probes drive "the command builder, the gold reader and the provisioning contract", and the test drives "the remaining on-disk refusals". In fact the probes cover only 39, 85, 138, 172 and 222, and the test covers 69, 72, 83, 87, 90, 93, 96, 99 and the on-disk set. Nothing drives these sites in video_playback_fixture.mjs:
- 42 needs an output directory
- 88 not an object
- 91 different workload
- 105 no encoder version
- 123 no probe facts
- 126 probe frame count
- 142 decoded frame plane digest

The refuses text names 126, which N4 added, but nothing drives it.

Fix: probe them, since `_VIDEO_FIXTURE_GOLD_BUILDER` already builds the input to mutate. Or list them in the limit as watched by nothing.

## Smells

S1. The bench.video-rss.sampler-loop probe has a runaway failure mode (18682).

Its `wait: async () => {}` makes the sampler loop a pure microtask chain. The probe then awaits `setImmediate`, which can never run while that chain is live. The probe terminates only because line 51 refuses on the first pass.

I measured this on a scratch copy with lines 50-51 deleted: the snippet never reached `stop()`, grew to 4.5 GB maximum RSS and aborted with a heap OOM after 14 s (status 134).

Scenario: a real regression of that guard turns this floor probe into a multi-GB allocation on CI and on developer hosts, not a clean "accepted".

Fix: make the injected wait yield a macrotask, for example `wait: () => new Promise((done) => setImmediate(done))`, or have inventory throw a labelled error on its second call.

S2. The bench.video-rss limit and note give a false reason, and leave three sites unnamed (18701, 18710).

"Nothing outside the loop can tell them apart" is true of the message and false as a reason not to watch them. An input that fails only one check isolates that check:
- A valid inventory and read with `clock: () => NaN` refuses at rss.mjs:57 alone.
- Two pids whose safe byte counts sum past 2^53 refuse at 55 alone.

Deleting 55 or 57 today leaves every gate green.

Line 78 ("observed no process sample") is also driven by nothing. rss_test.mjs:53 accepts `/collection failed|no process sample/` and in fact hits the first. None of the three is named as unwatched.

Fix: probe 55 and 57 with isolating inputs, and 78 with a stop before the first read. Or name all three in the limit.

S3. The second "identity marker is outside the visible canvas" site, video_playback_page.mjs:137, has no probe or test (18573).

discover merges it into 129 by message. The marker-outside probe pans the marker fully off-canvas, so it fires at 129 only. The per-sample clipping refusal at 137 is the partially-clipped case, which is what the probe's note describes ("a clipped or stale region"). Deleting 137 leaves everything green.

Fix: add a probe whose pan leaves the bounding box partly on the canvas, or name 137 in the limit.

S4. The needs-io probe's control is a refusal, though a healthy control exists (18413).

The control expects "no gold record" at status 1. `_VIDEO_FIXTURE_IO_HEALTHY`, added in the same patch and used by no-stream, is a real accepting run of the same `ensureVideoFixture` call.

Fix: use `control=_VIDEO_FIXTURE_IO_HEALTHY` and drop control_status and control_expect.

S5. "Needs ffmpeg on the host" is not why the remaining video-synth refusals have no probe (14050).

The unit suite reaches `probe_clip` with `mock.patch.object(video.subprocess, "run", ...)` in pure Python and no ffmpeg (test_video_synth.py:108). The same patch reaches:
- `probe_corpus_clip`'s four refusals (video_synth.py:154-163),
- `probe_clip`'s 262 and 269.

The floor sandbox can drive all six. This is the class pass 1 S2 named. The handoff admits the real reason ("a mocked host process the probes do not fake").

Fix: probe them with a patched subprocess.run, or state that reason.

## Nits

N1. 9153: the comment says "one laid-out 64 by 32 canvas", but `_VIDEO_PAGE_READ_REALM` builds a 64 by 64 canvas with a 64 by 64 rect.

N2. 13986: the reader-depth-domain note says a twelve-bit plane "would be read through the eight-bit word contract instead of refusing". With the depth check deleted, the probe's 8192-byte plane is refused by the plane check at video_synth.py:77. The probe still detects the deletion, but the note describes a different input.

N3. 16926: "finds no video row to mutate, which a healthy sandbox never is" does not parse. Suggested: "which never happens in a healthy sandbox".

N4. 9140: `_VIDEO_RSS_SAMPLER_HEALTHY` gets its one sample before stop only because of an exact count of two `await Promise.resolve()` microtask ticks. A change in Node's await tick count would turn it into "no process sample". It copies rss_test.mjs:52, but a control should not depend on the number of ticks. Gating stop on a promise that read resolves would remove the dependency.

D 3 / S 5 / N 4
