# F-241 whole-feature frontend source review, pass 1

Reviewed frozen tree ed45b99a9c99804df2437df4edf8f3278cfdd681 against feature base bcb40b67de72f7682c7499105e0a81e369389726 in /private/tmp/ocelli-s48-f241-final-review-union.

Result: 2 defects, 0 smells, 0 nitpicks. This source closure pass is not approvable yet.

Reviewer: Codex folder_browser_harness. Implementation participants are GLM and Codex root as identified in the shared handoffs. The new benchmark composition tests were authored by review_benchmark_checkpoint, with root correcting the writer mock return and discriminating second-open delay. I did not author those tests or the production material covered by this verdict. My earlier Folder browser harness authorship excludes examples/folder-viewer/tests/browser/video.mjs and video-colour.mjs from this approval, as directed by root. The native reviewer owns those files and the pixel-pipeline publication. Rust, native lifetimes, corpus providers and benchmark production are the other review lane's scope.

Canonical CLAUDE.md, WORKFLOW.md, microscope workflow and DICOM skills govern this review. The source identity inventory is /private/tmp/F241-whole-feature-frontend-reviewed-source-hashes.json. All 41 recorded paths matched the frozen Git objects. No tracked files were changed.

## Defects

### D1, user-facing documentation still says implemented video playback is absent

Where: README.md:312 to315 and690 to691, examples/folder-viewer/src/more.html:184 and557.

The README says this page does not draw a video file yet, describes the old colour/decode refusal as persisting until later F-241 work, and says decoding through a real decoder is still a later part. The showcase comparison row marks DICOM video as Not yet and schedules playback and exact-frame workflows. The transfer-syntax paragraph again says the page does not draw video.

Those are false descriptions of this candidate's actual Folder page and library worker implementation. They conflict with the physical-frame functional receipts already supplied by root. Under the microscope workflow, false prose blocks completion even when outside the latest narrow implementation diff.

Repair these grouped claims to describe current candidate support and the actual named refusals. Retain explicit unintegrated-candidate status and outstanding acceptance work. Do not replace them with an unsupported claim of complete video parity or completed measurements. In use.html, the Stream registry statements at653,678 and696 correctly distinguish frame decoding from stream decoding. I found no equivalent blanket video-absence statement there. Its library integration guidance should remain consistent with any new usage text.

### D2, a retired successful cine continuation modifies the replacement run

Where: packages/core/src/video.ts:1860 to1868, inside #run after await settled.

The rejected-show branch checks retirement before modifying shared cine state. The successful-show branch increments lateFrames and assigns the shared schedule before checking retired(). An old accepted publication whose response delivery was delayed can therefore shift the schedule of a restarted run, even though the response correctly settles only its own historical request in #receive.

Independently derived legal sequence, with a four-sample25Hz table and a labelled virtual clock:

1. The first run presents0. Its show1 is physically accepted at40, but its response delivery is held.
2. Pause and restart at40. A new show0 establishes the replacement run, and its show1 settles at80.
3. Deliver the old successful show1 at100. Its old canvas revision cannot replace the new presentation, but its retired #run continuation re-anchors shared scheduling to100 and increments lateFrames.
4. The replacement frame2 should be issued at120, one40ms stream delta after its own frame1. Actual source issues it at140 and reports one late frame.

This violates the run-identity and stale-response isolation contract. A historical success must settle its own operation without mutating a newer run's state. Guard successful continuation liveness before both the lateness counter and schedule assignment. Include pause/restart and an adjacent rate-restart control in remediation review.

Reproduction: /private/tmp/F241-review-retired-cine-probe.mjs imports the actual compiled VideoSource and supplies a labelled fake protocol worker and clock. It acquires no decoder or browser and does not measure host performance. Own exit1, expected120, observed140, lateFrames1. The actual source SHA256 is53e2e5edcf3c5ed3dd71500e9d9d7751f3d1638581ffd04aa8e02dfea646c39a. The output is retained in /private/tmp/F241-review-retired-cine-probe.log.

Desired permanent regression patch: /private/tmp/F241-retired-cine-permanent-regression.patch. It adds one test to the existing cine describe in video.test.ts, reusing FakeWorker and fake timers. It delays only delivery of a success already stamped by FakeWorker, then asserts frame2 at120 and lateFrames0. This patch was provided for root to apply and execute. It is not yet an executed permanent-test receipt and does not approve its own eventual integration.

## Verified clean coverage

The wider inspection follows the public exports and option census through loader normalization, startup disposal, open reservation, response adoption, show, resize, presentation batching, query batching and terminal cleanup. Stream and instance bytes snapshot only their selected range before asynchronous ownership. DICOMweb retrieval owns the FETCHING phase, drops captured bodies before POSTED, preserves transport refusal types and never treats a newer unposted fetch as an accepted native replacement. Default fetch calls in the shared DICOMweb client, Folder page client and worker are bare calls through captured locals, preserving browser receiver requirements.

Worker source ownership uses accepted native epochs, with a second show qualification after selection. Canvas-effect revisions distinguish actual publications and clears from logical request order. Presentation applies packed commands and reads native state without duplicating the LUT arithmetic. Query packets transfer geometry down and bring bounded scalar RGB/statistic readbacks up, with exact request, epoch, frame and revision qualification. The query worker copies its owned native readback before bulk cleanup and does not reconstruct polygon geometry. Older batches retain original correlation rows when one kind is superseded.

Folder page, worker and upload sources were followed through their full private tuple: file, page, cell slot, issue, sample and epoch. Native reservation acknowledgement supplies authority independently of JS retarget acknowledgement. A cancelled upload cannot notify a later owner, and late copy qualification precedes HTTP upload. Per-cell queues bound auxiliaries, keep foreground priority and preserve release high-water authority. Source retrieval checks declared body length and cap, and teardown removes owned worker listeners and terminates the owned worker. These are source observations, not substitute physical canvas evidence.

The classic DOM integration was reviewed across main rendering, video window trials, live window dragging, visible grid publication, cached rasters, thumbnails, prefetch, readout, ROI measurements, source recovery, navigation, hidden cells and page exit. Accepted painted identity, labels and geometry are separate from requested navigation. Existing ordinary-image sharing remains on its original inflight/cache path. Video cache hits first restore the actual native want. Auxiliary and historical held-only reads cannot repost a lost source over foreground work. Body consumers recheck native file identity after settlement and own abortable readers. Video interval arithmetic uses exact adjacent BigInt differences before bounded host conversion, while ordinary Frame Time and slider policy remain separate.

Public registration, scoped ESLint globals, npm entry points, the additive video CI job, wasm-video CLI composition and size/source-provenance records were inspected. The CI job acquires actual host decoders and audits synthetic inputs before the library/Folder controls. No hosted pass or benchmark result is claimed by configuration alone. The separate video budget records a measured historical artifact and an explicit unchanged-compile-input bridge, rather than claiming a fresh build at this closure tree. The full-base diff also contains previously accepted F-281 remapping and F-271 instrumentation changes, which were distinguished from newly authored F-241 work.

The prior six-path DW/CI/oracle pass2 at cf58 is reused with unchanged relevant source bytes. Core browser SHA256 remainsc97121c0658994c5a3188e08ae9d376c512848461955a2aaa17d6b52b527a9a4. The final persistent AC26 census follows every DW row's cleanup and observes both forbidden object classes without resetting the passive probe. Exact unsupported-record matching remains bounded by permitted manifest identity, UID, boundary and refusal cause. The earlier pass2 report is /private/tmp/F241-root-DW-oracle-CI-independent-review-pass-2.md. Its clean bounded verdict does not close D1 or D2 above.

## Evidence and limitations

Executed now: the new benchmark composition selection, node --test tools/bench/tests/video_playback_composition_test.mjs, own0 with6 passing. It drives actual installed first-frame helpers and asynchronous decode-probe orchestration with labelled services. Cleanup failures reject otherwise green subjects, primary failures retain identity, and the second open uses its own35-unit delay and second physical commit rather than the first10-unit observation.

Executed now: BenchmarkWriterCompositionTests through the repository's existing Python interpreter, own0 with4 passing. It extracts the real writer function AST and substitutes explicitly labelled encoder/wrapper services. Both workloads share the declared pool, wrapped digests match the supplied bytes, unrelated input is refused before generator acquisition, and wrapper failure publishes no wrapped digest. No encoder ran. The initial worktree-local .venv invocation returned127 because that path does not exist. The corrected absolute repository interpreter executed the four controls successfully.

Executed now: the additional actual-VideoSource virtual-clock composition probe above, own1 for the intended D2 semantic assertion. No production mutation was needed to expose the defect.

Prior receipts supplied by root remain separate evidence:92 actual library Chrome controls passed,141 reference producer rows completed, and133 candidate comparison rows yielded74 pass,59 declared unmeasured,0 fail and0 absent. Those are not133 scored passes or video parity. Root additionally reports the late-ImageBitmap v3 negative hit only the intended final AC26 census and restored92 passed with unchanged source. Earlier v1/v2 setup failures remain uncredited. I did not rerun these acquisitions.

No browser, GPU, Cargo, encoding, security check, full gate or performance acquisition was run in this lane. Native arithmetic, multi-PPS coverage and converted-raster admission remain the native review lane's own findings and verdict. Safari automation is externally unavailable, and timing/memory acceptance remains deferred. This is frontend source closure work on an unintegrated candidate, not feature completion or a whole-sprint review.
