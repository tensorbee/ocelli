# S48 census review, tree c5ace5b7 to e98b321a

Line numbers are in scripts/guards/catalogue.py at e98b321a unless another file is named.

## What checks out

- Only the catalogue, the budget and the runbook changed. No guarded file was touched.
- Budget, compared key by key: four moved (comparison-runtime 52 to 53, runner 20 to 22, catalogue 92 to 104, corpus 46 to 49, corpus-synth 21 to 25) and ten new entry_sites were added. Nothing else moved. The keys are not sorted, which shows `--record` was not run (see N1).
- Every count matches what discover() measures. The twelve catalogue payload sites are 9064 to 9249: ten `labelled control` throws and two SandboxError builders. Not refusals, so the 92 to 104 re-record is justified.
- I ran all 31 new probes. All went red, and all 14 controls went green. I traced the mutations by hand for every probe: each one goes green (fails as a probe) if its own guard line is deleted, so none passes vacuously. The healthy controls are built from module exports and tracked data, not copied from the guard.
- Census OK (1704 sites, 0 watched by nothing). `--check-runbook` exits 0. No em-dash and no prose semicolon in the added text.

## Defects

D1. The comparison-runtime probe and its control depend on the operator's environment and can start real work (17970 to 18003).
`runComparison({ video: true })` and `runComparison({})` leave `options.environment` unset. `executeComparison` (comparison_run.mjs:762 to 767) then reads `process.env.OCELLI_VIDEO_DIR` and `OCELLI_PSEUDO_DIR`. `scrubbed_env` (sandbox.py:72) strips only `GIT_*`.
Scenario: on a host that exports `OCELLI_VIDEO_DIR` or `OCELLI_PSEUDO_DIR`, which run.mjs and the bench docs tell an equipped operator to set:
- the probe gets past line 767,
- then runs compareExclusive, mkdir and lock, `prepareBuild` (a real release build) and browser launch inside the floor sandbox,
- the control likewise runs a real image comparison.
The run.mjs probes already guard against this with `delete process.env.OCELLI_VIDEO_DIR`.
Fix: pass `environment: {}` in both calls.

D2. The video-synth limit claims coverage that does not exist (13907).
The limit says the host encoder and decoder refusals and the ffprobe fact checks are covered by `ActualProbeTests` and `DecodedGoldTests`. Nothing in scripts/tests calls these:
- `probe_corpus_clip`'s four refusals (video_synth.py:154, 156, 159, 163),
- "host corpus encoder failed" (184),
- "host fixture encoder failed" (294),
- "fixture probe has no unique video stream" (262),
- "actual fixture frame count or key-frame facts differ" (269). ActualProbeTests mutates only the profile, level, rate and height fields, and the random-access path.
Fix: name what is really covered and say plainly which refusals have no standing test, or add the tests in a follow-up story.

D3. The video-corpus-audit limit claims coverage for the extraction loop and the refusal controls (13999).
`audit_video_rows` (video_corpus_audit.py:170 to 195, ten refusals) is only ever mocked (test_video_corpus.py:188). `native_refusal_controls` (114) is never called. `NativeArtifactProvenance` covers only `resolve_native_producer`, and `ClosedNativeFacts` covers only `validate_native`. The CI video job runs only the accepting path.
Fix: correct the limit.

D4. The bench.video-page-observe limit claims vm coverage of the page-side refusals (18267).
video_playback_page_test.mjs drives only two refusals: "not the accepted metric" (line 31) and "shared seek helper" (line 135). None of these appears in any test:
- "never received the accepted identity reader" (85),
- "no visible canvas" (90),
- "not laid out" (94),
- "marker outside the visible canvas" (129),
- "posted no video file" (165),
- "no physical commit" (168).
Fix: correct the limit, or probe them (see S2).

D5. The bench.video-rss limit claims injected-service coverage of the sampler loop (18316).
video_playback_rss_test.mjs never injects an invalid inventory, total or clock. "invalid owned process inventory" (rss.mjs:51), "invalid owned RSS total" (55) and "invalid RSS sample clock" (57) are not driven anywhere. They all collapse into "collection failed", so a test cannot tell them apart.
Fix: correct the limit.

D6. The bench.video-comparison limit describes refusals this file does not hold, and misses the ones it does (18412).
- This file has no launch, cine, seek, memory or build refusal sites. Its 17 sites are definition refusals plus three runtime ones.
- Those three runtime refusals, "comparison interrupted" (comparison_video.mjs:303), "no src assignment or no physical paint" (392) and "paint before its src assignment" (395), appear in no test.
Fix: rewrite the limit against the real 17 sites.

D7. 29 of the 31 new probes are in-memory level-1 calls but are recorded as level 3.
`_python_guard_call` and `_node_guard_call` state "A level-1 run" in their own docstrings, but no new Probe sets `level=1`. Every in-memory probe in the base catalogue (104 of them) does set it. The regenerated runbook therefore shows "level 3" (the guard's real argv) for all of them, for example rows 476, 662 and 707. Only the two corpus.video-* probes really are level 3.
Fix: add `level=1` to the 29 probes and re-render the runbook.

## Smells

S1. video-synth.depth-domain covers one of three call sites (13848).
The probe drives only `raw_frame` (video_synth.py:49). Deleting the same check in `identity_from_luma` (75) or `decoder_command` (106) leaves it red, and no test asserts "eight or ten". The note's "One site, three call sites" reads as though all three are watched.
Fix: add probes for the other two call sites, or say in the note that they are unwatched.

S2. Several "no floor probe" reasons are false.
- bench.video-runner (18336): its test drives both refusals in plain node with fake services.
- bench.video-page (18434): comparison_video_test.mjs:555 to 690 runs the page source in a vm realm and drives two of its five refusals.
- bench.video-rss (18316): `startVideoRss` is pure node with injectable services.
- bench.video-page-observe: its own limit admits vm evaluation.
The rule puts a probe wherever a floor sandbox can drive the refusal.
Fix: probe them, or state the real reason.

S3. The video-synth `refuses` text is wrong (13813).
It says "not divisible into the 64 by 64 marker grid". The code refuses odd dimensions (video_synth.py:38), and 66 by 66 is accepted.

S4. The bench.video-page-observe text overstates what the guards check.
- The "accepted metric" check is `readerSource.includes("neutral patch")` (page.mjs:33). A copied reader that carries those words passes, which contradicts the note at 18243.
- The "function source" check is `includes("function")`. The probe's `() => 0` is a valid function source, so the note "would install a page helper that cannot run" is false.
Fix: describe these as substring checks.

S5. Some sites in probed entries have neither a probe nor a test, and no limit text says so. Each such entry is counted in the census's "carrying a probe" bucket.
- video_playback_metrics.mjs:69 "cine presentation is invalid".
- video_playback_fixture.mjs:172 "has no stream" and 222 "needs io services".
- corpus_synth.py:1971 and 1973, the fragment-shape refusals. The limit at 13795 says "for the same import reason", which implies a unit test, and no test exists.

## Nits

N1. The budget keys are not sorted: bench.video-* comes before bench.tier-startup. `--record` writes `sort_keys=True`, so the next record will reorder them.
N2. There is a double space at 18320 ("the  twenty-millisecond").
N3. "each is exercised by the probe that carries it" (16767) is false for the two SandboxError builders, which fire only when the manifest has no video row.
N4. The bench.video-comparison `refuses` text lists the unknown workload label twice. The bench.video-fixture `refuses` text leaves out fixture.mjs:95, 126 and 129.
N5. The marker-grid probe's fragment pins the "at least64" typo, so fixing that typo turns the probe red. Note this in the probe's note.

D 7 / S 5 / N 5
