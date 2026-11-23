# F-241 final union independent source review

Verdict: revision required. 5 defects, 1 smaller issue, 0 nitpicks.

Reviewed immutable tree `4bf7eecc0d2b376656abe39b3c816437f420e45e`, composed in `/private/tmp/ocelli-s48-f241-final-review-union`. Component A `a62864b958ba164f668117fa1fce3ca75068d659`, B `6a9452a824a07ad8cc7ecef1790a901483214f1d`. Common checkpoint `97a34cbd07dfe6f5eb891dbf746868aa784409f3`. Scope is the benchmark component delta and its actual producer integration, not approval of root's accepted primitives or the complete sprint. No source or canonical documentation was edited.

## Defects

1. **Actual subject cannot use its async decode probe.** `tools/bench/src/runners/viewer_video_playback.mjs:262` obtains `services.probe(page)` without awaiting. The default calls async `attachDecodeProbe` in `video_playback_decode.mjs:84`. At runner line 273 it calls `probe.countsByScope()` on that Promise. Actual default probe composition deterministically throws TypeError. Await acquisition and preserve disposal on all failure paths. Existing runner tests supply synchronous probes and miss this seam.

2. **Subject cleanup skips native stop after browser close rejection.** `tools/bench/src/runners/viewer_video_playback.mjs:383` awaits browser.close before stopViewer without a nested finally. Browser close rejection bypasses native cleanup. The following stopViewer also swallows native cleanup failure. Attempt both owned cleanups, preserve primary errors and invalidate unsuccessful cleanup. CPU composition with a rejecting browser records zero native stop calls, expected one. This is the unrepaired subject half of checkpoint D10. The reference/comparison actor rollback half is repaired.

3. **Real producer never emits the digest now required by the fixture reader.** `scripts/corpus_synth.py:2000` generates the stream and wraps the Part 10 file, then returns at2009 without updating the stream gold. `video_playback_fixture.mjs:118` requires gold.dicom_sha256. New real fixtures are rejected even after generation. Extracting and executing the actual frozen writer function with labelled fake generator/wrapper confirms the produced gold has no matching Part 10 digest. Add the digest only after actual wrapped bytes exist and validate the writer/reader composition without encoding.

4. **Both subject workloads cannot share the producer output root.** `scripts/corpus_synth.py:2005` rejects any other entry in out/dicom. The actual runner provisions hd and sd sequentially under the same outDir at runner lines341-342. After hd, sd therefore raises `benchmark DICOM input directory is not isolated`. Actual frozen writer AST composition with fake bytes proves this exact failure, independently of defect3. Keep workload isolation while allowing the declared two-workload producer/runner contract.

5. **Comparison reads first frame before physical presentation.** `tools/bench/src/comparison_video.mjs:403` waits only for the series listing before evaluating videoFirstFrameSample at407. The actual Folder page sets that listing at `examples/folder-viewer/src/page.html:2916` and invokes startViewports at2921 without awaiting presentation. Thus ordinary delayed decode produces an unavailable first-frame row before the endpoint has occurred. Actual openClipFirstFrame composed with the actual serialized sample in a separate VM realm fails with `no physical commit followed the file post`. Wait for the current opening's physical commit, using a watermark and the current file-post interval. Reopened memory-session clips must also not reuse the preceding opening's filePosts[0]/first commit.

## Smaller issue

1. **Cross-lane test gold is stale.** `tools/bench/tests/comparison_video_test.mjs:89` constructs gold without A's mandatory Part 10 digest. The six changed CPU suites on the actual composed provider sources yield 67 pass, 1 fail, own exit1. Add the real contract's digest and matching injected io.digest response. This is an integration-test update, not permission to relax validation.

## Checkpoint finding disposition

Checkpoint D1 context ownership, D2 real import/bundle, D3 Chrome channel/version, D4 accepted identity reader and64x64 witness, D5 reference play/pause, D6 first-frame shape retention, D7 per-side N, D8 video text publication, D9 mode-owned artifacts and D11 reference clock placement have concrete source repairs and passing CPU controls. D10 remains partially open as defect2. S1 broad lint block is removed in this exact union and legitimate module-local globals added. S2 architecture names actual Folder-route owners.

Root's seven shared-provider concerns have source repairs: request-owned clock and refusals, installed serialized seek helper, invoked decoder script, retained Worker objects, readiness before subject input, fresh worker/physical commit decode proof, and actual Part 10 validation. Their changed CPU suites pass, but default runner composition and real producer seams above prevent full acceptance. No assertion here approves eventual measurement availability or establishes an AC24 figure.

## Evidence and limits

Review-only snapshot `/private/tmp/F241-benchmark-final-review-CPU` contains frozen components and only local diagnostic additions. The final union differs from the reviewed component benchmark sources only by the legitimate local-global comments, verified with git diff. Root's shared registration/lint changes were inspected in the exact union.

- Six changed Node suites, including actual esbuild positive build and invented-export negative: own exit1, 68 tests, 67 pass, 1 fail, with the sole failure in smaller issue1. Actual serialized seek/script controls pass in their CPU realms.
- `tools/bench/runner_review_probes.mjs`: two desired-contract semantic failures, own exit1. Actual async probe integration and native cleanup ownership are challenged through the real subject orchestration. All pages, browser and process inputs are labelled injected fakes.
- `tools/bench/open_review_probe.mjs`: one desired-contract semantic failure, own exit1. The actual sample function is serialized into a separate VM realm rather than called directly with a retained module closure.
- AST-only execution of actual frozen write_benchmark_video with explicitly fake generator and wrapper: missing digest and HD-then-SD isolation failure both reproduced. No encoder was invoked and no DICOM fixture was generated.
- Parent reports its separate functional pinned5.8.2 reference proof passed all60 shuffled identities with proper media byte-range transport. This is parent evidence, not independently rerun here. The earlier diagnostic transport failure is not counted as a product defect.

No browser, GPU, Cargo, real process sampler, performance acquisition, RSS/HWM, security suite or large fixture encoding ran in this review. Node's incidental test-duration output is not a performance result. No thresholds, baselines, tolerances or gates changed. This is a verdict on the exact frozen union, not acceptance of any later repair tree.
