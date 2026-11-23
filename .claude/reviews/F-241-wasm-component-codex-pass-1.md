# F-241 wasm component source review pass 1

2026-11-16. Product author: GLM. Independent reviewer: Codex `/root/review_f241_identity`. Root Codex concurs with these bounded findings and has assigned the repairs to GLM. Final repaired-tree review remains open.

**3 defects, 0 smells, 0 nitpicks. Changes required.** This is a component source review of the returned wasm slice, not full F-241 acceptance, browser proof, artifact certification or final verification.

## Exact source scope

Reviewed delta from clean native checkpoint `a8d31c30f357ac365ef27b9a76b79fea43d8fa7f` to staged component tree `3c24f4d2c6847aba99e050b9b4aa99ac45761c24` in `/private/tmp/ocelli-s48-f241`. Complete changed source blobs were saved from that exact tree, rather than treating the mutable working copy as the reviewed identity. The eight-path delta comprises video/session/glue, the native real-identity test extension, graph checker/catalogue, census budget and generated runbook.

Evidence and exact all-eight hashes: `/private/tmp/S48-F241-wasm-source-review-pass1-evidence/identity.json`. Main source SHA256: video.rs `95c9d72d0c1938371af3082ae8c05942662d36b348064bd2c545717eb5b61f7c`, video_glue.rs `e0e2dd238e499ad9afe8324440bae6dbb99106f41cad3431ac60c18db4e60f0f`, session.rs `d44012238dfae28fd26b4e02234b9734eda6d379bdb84e1a7917f46797aaca07`, native video_stream test `a417e55eedcc2808af00728610f6f45329a85741052ef3ee5a6359aaf2df28e4`.

The index moved during review for root-authorized formatting of frame_open.rs and render/cpu.rs. A comparison with 3c24 therefore correctly returned 1, with only those two paths differing and no unstaged tracked changes at that observation. I inspected that narrow delta: import ordering, wrapping and the formatter's redundant return-semicolon normalization, without an apparent behavioral change. This report remains pinned to 3c24. It does not silently approve the moving final tree or substitute for the promised formatter-equivalence proof and final checks.

No tests, builds, compiler, browser, GPU, timing, benchmark or measurement command was run. No worker/index/canonical file was edited. Source inspection, git comparisons, snapshots and hash calculation are the only own operations.

## D1: required native owned-transaction controls are missing

`crates/ocelli-wasm/src/video/video_glue.rs:259-269,283-383,877-951`, `session.rs:1816-1823`, new video tests around `video.rs:2410-2650`.

The new claim ordering and intent policy live only in wasm glue. The sole new Session test asserts next_nonzero wrapping. New video tests exercise pure preparation, typed error mapping, manufactured outcome JSON and disagreement metadata. They do not exercise production owned claim logic with an actual Session.

The approved appendix and explicit wasm assignment require actual native Session bulk/transaction controls: current-ticket consumption once, foreign/missing ticket preserving slot and intent, owned bad length consuming its own vector and retiring the older candidate, and following successful allocation/preparation. Pure preparation of a malformed instance does not prove when the transaction stamps its intent. The existing standalone Session take_bulk tests are valid lower-level evidence, but cannot fail if claim_owned moves its stamp after length validation or lets a foreign request retire another candidate.

Expose the minimum concrete shared claim/intent logic to native tests and call that same logic from the wasm wrapper, without a new generic/framework or duplicate policy. Add actual Session controls for the assigned ordering and retention cases. Native result immutability/control evidence must remain distinct from later held actual WebCodecs continuations. This is a missing explicitly assigned regression boundary, not a claim that a new runtime misbehavior has been executed by this reviewer.

## D2: standalone resolved graphs do not refuse the new parser

`scripts/decode_graph_check.py:37-38,309-323`.

The manifest now correctly recognizes named dep:ocelli-dicom, strong and weak references outside video-worker. The resolved standalone classifier still excludes only wgpu/naga/ocelli-render/ocelli-codec from decode and checks only that render contains wgpu. It does not reject ocelli-dicom in either standalone graph.

Thus the classifier accepts a successful decode graph containing ocelli-dicom and a successful render graph containing wgpu plus ocelli-dicom. This follows directly from its pattern and branches, without executing a test or mutating a manifest. It contradicts the required independent standalone parser exclusion at this consumer boundary. The video allow-set alone cannot establish that property, since it is relative to the render graph.

Extend the existing resolved classifiers narrowly to refuse ocelli-dicom in standalone render and decode, retaining all earlier refusal conditions. Add focused healthy/leaking resolved-tree controls. Actual current clean graphs are useful evidence about this source, but do not establish the guard's specified future refusal behavior. No broader alias or security suite is requested.

## D3: new exact-set probe does not isolate the parser requirement

`scripts/guards/catalogue.py:10353-10388`, probe `decode-graph.video-worker-exact-set`.

The red snippet is labeled “exact set without dicom”, but includes dep:ocelli-dicom and omits every required web-sys binding. It therefore remains red if the checker stops requiring the parser edge. Its note claims refusal of the missing parser case, but the fixture does not construct that case.

Build this red control from the actual healthy manifest and remove only dep:ocelli-dicom, preserving all other required bindings. The healthy control should remain the actual unmodified manifest. Establish semantic red against omission of that exact checker requirement, then restore exact source and rerun green under the author's authorized checks. Keep additional-edge refusal separately named if retained. Reconcile catalogue/census/generated runbook through the existing process, without weakening counts or gates.

## Confirmed source corrections and boundaries

All three preliminary source issues are corrected in 3c24: support Result is captured before the await continuation checks intent and only then propagated, so stale false/rejected answers become Superseded16, release invalidates pending open intent before dropping the accepted source, the module-wide dead_code waiver is removed.

Owned ticket recognition precedes stamping, owned length validation follows it, and both raw and instance inputs use one preparation/install path. The bounded native provider uses the existing 64MiB cap and typed patient-safe errors. The Part10 body owns UID and BitsStored, and rejected auxiliaries/unknown kind carry no input values. Invalid preparation does not Scroll or clear the last accepted frame. Successful install captures the actual configure_stack_of epoch and candidate-owned metadata in the same synchronous continuation, preserving local results without rereading global error/metadata after await. Epoch is used as equality identity, and the Session wrap rule remains intact.

Disagreements use visible width/height and actual sample count, plus syntax-based Planar/BitsAllocated expectations. They carry numeric facts and static field/basis names only. Planar mismatches never rearrange the decoded layout. The real identity fixture now also calls the bounded encoded provider on the same one-fragment file and compares exact prepared facts with the already byte-identical, production-demuxed result. Later actual production browser composition is still separate.

Root reports author CPU checks green at 3c24, with formatting still requiring the separately authorized mechanical cleanup. Author completion, final artifact/source hashes, release graph/size receipts and later browser compatibility/race proofs were not final at dispatch. This report claims neither own execution nor final author-validation success. The missing native controls and two graph-proof defects are not waived by an actual-graph green result. Root has routed all three for bounded GLM repair. Future TS adoption/commands and actual WebCodecs race proofs remain the next assigned phase rather than extra findings here.
