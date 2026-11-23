# F-241 repaired union independent review, pass 2

Verdict: revision required for one remaining first-frame qualification defect. 1 defect, 0 smaller issues, 0 nitpicks.

Exact reviewed tree: `cf58c7dc876dbab1163cd41003fcb2b436cdd769`, over `4bf7eecc0d2b376656abe39b3c816437f420e45e`. Source was read from immutable Git objects and extracted into `/private/tmp/F241-benchmark-pass-2-CPU`. No production, test or canonical documentation in the shared worktree was changed. Scope is the repaired benchmark provider/caller/producer seams and prior review findings. The separate core video census-only change is outside this bounded benchmark verdict.

## Remaining defect

`tools/bench/src/comparison_video.mjs:617` accepts every nonnegative safe integer as a qualifying first-frame identity. An actual physical first commit carrying identity11 produces successful measured first-frame cells and no miss, even though this workload starts at identity0. The subject correctly qualifies identity0 at `tools/bench/src/runners/viewer_video_playback.mjs:125`. Root's stated repair contract also says a wrong physical identity should remain a recorded miss rather than waiting until the correct frame appears.

CPU challenge `/private/tmp/F241-benchmark-pass-2-CPU/tools/bench/first_identity_review.mjs` imports the actual collector and injects only actor acquisition/open observations. Both actual summary cells become `measured`, trial identities remain11 and missCount is0. Own exit0 proves the observation about current behavior. The injected latency7 is labelled test data, not a measurement. Require the initial identity0 at collector qualification, retaining the new first-physical-commit wait. A wrong frame must be recorded immediately as a miss, not converted into a wait for a later correct frame. Add a wrong-integer-identity control alongside the existing missing-identity controls.

## Prior findings now repaired

- Actual async attachDecodeProbe is awaited inside the session error/cleanup scope. Optional asynchronous disposal is awaited. The test composes the real provider with the actual subject orchestration.
- Browser and native cleanup are independent settled attempts. Primary errors survive cleanup failure. Single cleanup errors remain actionable and multiple failures are aggregated. Renderer page close no longer silently disappears.
- Actual producer adds the actual wrapped Part 10 digest only after successful write_video_instance and retains returned generator gold provenance. The preserved dictionary matches actual video_synth.generate's return contract.
- Producer permits only the declared HD/SD file pool, checks unrelated entries before generator acquisition, and permits both workloads under one output root. Each downstream page still receives its individually staged file.
- Comparison captures the current opening's file-post index and physical-commit sequence before input. It waits through the installed actual first-frame helper after listing, then samples that same opening. The helper remains backward compatible on fresh subject pages. Reused page timing cannot fall back to the previous opening.
- Cross-lane gold/IO test fixture carries mandatory Part 10 digest. The new composition suite is registered in both exact runner lists.

## Independent CPU evidence

On frozen cf58 source, own command exits were read directly:

- Seven scoped benchmark suites: 74 tests,74 pass,0 fail,0 skipped, exit0. Includes actual reference esbuild positive/invalid-export negative, worker script execution, serialized seek clocks, actual provider composition, cleanup, and first physical commit/current-opening controls.
- AST-only real writer controls:4 tests,4 pass, exit0. No encoder or fixture generation is invoked. The two-workload layout, distinct wrapped digests, retained generator provenance, early unrelated-input refusal and wrapper-failure ordering are covered.
- Actual collector wrong-first-integer probe: own exit0, both sides measured,0 misses. This establishes the remaining defect above.

The initial local snapshot-extraction attempt ran from a non-Git directory and failed setup. It was corrected before the above frozen-source runs. That failed attempt and its old-source test output are not verification evidence.

No browser, GPU, Cargo, real sampler, RSS/HWM/performance acquisition, security suite or broad gate ran here. Parent's separate real reference/browser functional checks are not counted as independent results. Test-runner wall-clock durations are incidental CPU test output and no performance claim is made. No tolerance, threshold, baseline or gate was changed. This verdict applies only to cf58 and cannot approve a later repair tree without checking that delta.
