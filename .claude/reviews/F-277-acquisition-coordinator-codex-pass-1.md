# F-277 acquisition coordinator independent review

Date: 2026-11-16. Independent reviewer: Codex /root/review_f279. Codex root concurs after checking the same finalization and identity paths.

**3 defects, 0 smells, 0 nitpicks. Changes required before any acquisition.** This review covers coordinator identity/lifecycle only. It does not assess the full F-277 feature or grant measurement execution.

Reviewed schema-5 script `/private/tmp/S48-F277-fresh-ac1-coordinator.py`, SHA-256 `6dc38098aeefe9d9e43e5d52988cb529181c7699b63166b3e044c1ca615e7868`. Its pinned instrument tree is `fa29caa6ae761ba8924d50be24b70610469ac0ae`, distinct from historical native build tree `603fae2e31cc5bf43944e982519ad89aeb8905ba`. The binary pin remains 2997472 bytes and SHA-256 `e442ce36f27db52b949b8e7986df4cca2b92838686cf6c92f3a51da785e56a0c`. These are the coordinator's selected identities, not a new actual build observation by this reviewer.

Read the full coordinator, root's preliminary/residual findings, the approved sequence-amendment review and the supplied inert-control programs. Own controls imported the coordinator without main, replaced all subprocess/observation providers with inert functions, and used only small disposable metadata files. Results are `/private/tmp/S48-F277-coordinator-independent-fake-results.json`, own Python exit 0. No acquire mode, real child process, benchmark, viewer, HWM collector, build, browser or GPU ran.

## D1: returned cleanup uncertainty still discards the owned handle

At lines 399 and 421 to 423, a normal return from end_group reaches the finally block with keep_handle false regardless of its returned cleanup status. The retention check at lines 413 to 419 runs only when cleanup or supervision raises. Consequently, an ordinary returned liveness error or still-live group clears CURRENT_PROC. The pair is invalid, but the caller cannot subsequently finish owned cleanup. Main's abort handler also cannot recover that discarded handle, and a normal invalid-pair return does not enter that exception handler anyway.

Own fake Popen/supervise/end_group control returned an exited leader plus `{groupConfirmedGone: false, reaped: true, error: inert liveness uncertainty}`. The pair was correctly invalid, but CURRENT_PROC was None. No actual process was created or signalled. The provided lifecycle controls cover cleanup raising, not this returned-error path.

Minimum fix: evaluate cleanup completeness for every end_group outcome. Retain ownership until confirmed group absence and reaping, and route an incomplete returned result through an explicit final owned abort/refusal path before returning final evidence. Preserve both cleanup attempts/results. Add inert returned-uncertainty and returned-still-alive controls, alongside the existing raising controls. A retained handle that is never acted upon before coordinator exit is insufficient.

## D2: the after fixture check trusts a replaceable manifest

At lines 304 to 306 preflight records the fixture manifest as readable, but lines 354 to 364 re-read the current manifest and compare current files only against that new content. They do not use or compare the frozen preflight snapshot. Missing/empty files defaults to an empty loop with files_ok true. Replacing the manifest and changing the files to match it can therefore be called unchanged.

Own fully inert after-check supplied a nonempty original fixturePreparation snapshot, then replaced only the current disposable identity manifest with `{files: []}`. All other identity providers were fixed healthy fakes. working_directory_unchanged returned true, including fixtureFilesUnchanged with an empty files list. No actual synthetic image or corpus bytes were read.

Minimum fix: validate the expected nonempty fixture identities before acquisition and retain their exact path/size/digest snapshot or manifest hash. Afterward compare manifest identity and every original fixture's physical size/digest against that frozen snapshot. Reject removed, added, duplicated, repointed or empty identities. Add an inert original-snapshot versus replaced-manifest control, plus changed-file and clean controls. Do not invent a new fixture or inspect clinical data.

## D3: sampler finalization errors can skip the guaranteed after observation

At lines 493 to 507 the finally scope calls sampler.stop before observe(after), without an inner try/finally protecting that observation. A failure in stop aborts this finalizer immediately. A concrete natural instance is Sampler.start failing before the thread starts, then Sampler.stop calling join on an unstarted thread. The outer main catches Exception, but the required after observation has already been skipped. Other stop failures can also lose the sampler summary.

Own fake sampler stop raised RuntimeError after an invalid fake pair. The recorded calls were exactly observe(before), start and stop. acquire_body propagated the error, and hostConditions had no after observation. No sampler thread or child was started.

Minimum fix: make sampler shutdown and after observation independently guaranteed, retaining shutdown exceptions as invalid evidence and preserving any authoritative sampler ownership/revocation state. Track whether start succeeded before joining. A finalizer failure must not bypass after capture or mask an earlier pair failure. Add inert start-failure and stop-failure controls asserting invalid outcome, retained error and after observation.

## Confirmed repairs and remaining bounds

Safe argparse validation precedes directory creation, identity reads and process launch. Existing directories refuse without overwrite. The exact staged-set check includes tracked worktree drift and untracked inputs. The amended instrument and historical binary build identities remain separate. Host command nonzero exits become explicit observation errors. Normal end_group inspects the whole group rather than only leader status, and its escalation is independently group-based. The raised-exception path records the invalid pair and attempts final cleanup. The sampler's actual write is guarded by active under a lock, so revocation prevents a delayed observe from appending after that write privilege is withdrawn. The residual issue in D3 is finalization failure, not permission to omit that lock.

Diagnosis, underfloor and upper-bound-invalid outcomes have explicit nonzero results and preserve the fixed derivation. No retry/tuning or acceptance figure is introduced. Discrete during samples retain child liveness metadata and do not prove continuous host idleness. Root still must qualify actual host availability, exclusive ownership and retained raw observations. A clean subsequent review alone will not grant acquisition.

The supplied pure/drift/lifecycle logs remain author evidence. This reviewer did not rerun their real host-observation calls or elevate their counts into independent measurement evidence. No tracked or canonical files were edited, no nested agent or GLM assignment was made, and no acquisition was attempted. Root final review remains required.
