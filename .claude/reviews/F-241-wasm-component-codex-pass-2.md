# F-241 wasm component source review pass 2

2026-11-16. Product author: GLM. Independent reviewer: Codex `/root/review_f241_identity`. Root retains final review and integration ownership.

**0 defects, 0 smells, 0 nitpicks in the bounded source component.** All three pass-1 findings are closed. **Artifact size acceptance remains blocked.** This clean source result supplies no budget exception, final feature verification, actual browser proof or whole F-241 completion.

## Frozen identity and own work

Worker `/private/tmp/ocelli-s48-f241`, staged tree `5da715b903020502c92287c7555d20a735a38052`, unchanged HEAD091c85ad. Reviewed repair delta against `3c24f4d2c6847aba99e050b9b4aa99ac45761c24` and component union against native baseline `a8d31c30f357ac365ef27b9a76b79fea43d8fa7f`.

Saved exact tree blobs, inspected the complete bounded repair, shared helper/callers/tests, earlier lifecycle fixes, graph classifiers/probes, direct bounded identity extension, final author handback and formatter proof. Own git/hash operations returned exit 0. Current bytes equal the reviewed tree, cached comparison is exact, and unstaged tracked diff is empty at final observation. Evidence: `/private/tmp/S48-F241-wasm-source-review-pass2-evidence/identity.json`, with all ten component path hashes and retained author-log hashes.

No tests, builds, compiler, browser, GPU, benchmark or runtime measurements were executed. No worker, index or canonical tracked file was edited. Artifact reads below are identity verification of already-built files, not independent build or runtime evidence.

## Prior finding closure

D1 closed, `video.rs:307-322`, `video/video_glue.rs:247-260`, native controls around `video.rs:2479-2638`. The concrete shared helper accepts the actual Session and the existing intent Cell. It first takes only a current ticket, stamps intent immediately after successful take, and checks requested length only afterward. It wraps zero to one and returns the owned vector once. The wasm wrapper calls exactly this body with its actual Session and OPEN_INTENT. Reading the captured cell on successful return has no intervening await or separate transaction. No generic/framework or duplicate claim policy was added.

Native controls now use actual Session allocation and bulk bytes for foreign-ticket preservation, successful consumption/replay, owned bad length consumption with intent advance, and wrapping. The bad-length fixture configures a real stack, applies packed Scroll to sample 3, commits RGB samples through commit_selected_frame, and checks the real Session commitment plus unchanged frame bytes after refusal. This distinguishes a retained accepted source from a merely retained historical bitmap or a manufactured boolean. The foreign control verifies the original vector remains claimable, and replay cannot stamp again.

These controls prove the shared native claim boundary. They do not simulate actual browser support promises or replace the later held WebCodecs race controls. The source's existing single claim-to-preparation pipeline supplies the rest of that composition, with browser evidence explicitly pending.

D2 closed, `scripts/decode_graph_check.py:319-329`, new resolved classifier probes in catalogue around 10285. Decode and render classifiers now explicitly refuse ocelli-dicom by resolved package name. The corresponding red fixtures add the parser to otherwise valid graph text, retain successful return statuses and the render wgpu requirement, and name the expected refusal. Healthy controls omit only the parser. Existing decode exclusions are preserved. The manifest still refuses direct/strong/weak named parser activation outside the video route, and the video-worker dependency/bindings set remains exact. The allow-set contains the prior two video edges plus the pinned thirty-four parser-related package additions, rather than a blanket permission for future parser growth.

D3 closed, catalogue probe `decode-graph.video-worker-exact-set`. Its red fixture now loads the healthy actual manifest and removes only dep:ocelli-dicom. WebCodecs bindings and other edges remain intact, so it discriminates the missing parser requirement. The healthy control is unchanged actual source. The old misleading hand-constructed fixture is gone, and census/runbook updates remain additive.

## Earlier fixes, declarations and result semantics

The earlier three preliminary defects remain fixed: support outcome is captured, intent checked immediately after await, and only then false/error is propagated, release invalidates pending open intent before dropping the accepted source, the broad dead-code waiver stays removed.

Both numeric compatibility and new JSON-result entries share claim, preparation, support and install. Foreign input cannot retire another candidate. Owned malformed length/body does retire an older candidate but does not Scroll or clear the accepted Session. A stale support result settles 16 without overwriting a newer global refusal. Successful current install alone replaces decoder/stack and old waits, and captures actual Session epoch plus candidate-owned metadata before the local result settles. No post-await global reconstruction is introduced. Epoch remains an opaque equality identity.

Part10 preparation uses the approved native provider and unchanged Session cap, drops encoded-body/projection ownership before support await, and does not permit auxiliary UID/depth override. Safe typed Instance20 failures retain no input bytes, unknown UID, arbitrary attribute values or upstream debug dump. Disagreements preserve stream-visible dimensions, table count and syntax expectations without changing decoded layout or inventing decoded depth. The direct bounded identity fixture compares prepared facts against the same exact real payload already demuxed by the native control. No later browser identity claim is inferred.

## Formatting, validation and artifact bounds

The two previously authorized formatting paths match root's reproducible formatter proof `/private/tmp/S48-F241-root-formatter-equivalence.json`. Both formatter own exits are 0 and generated output equals the current postimage after removing only the exact stdout filename heading. The earlier failed heading setup is explicitly preserved separately. Inspection of the diff shows no manual behavioral change. Current frame_open SHA256 is `b48df32806b5f3f08135296a213938e2919feb2c2e3d6c6d8cb10aad67827165`, render/cpu is `7a05c9cf59914bfaf859ee776e475e2210477de4ba7c19fb96abacfe3bbee7fb`.

Author final handback reports 121 native wasm tests, CPU check/clippy/fmt success and semantic mutation restorations. The inspected final test log contains 121 passed and all four new native claim controls green. The inspected graph probe log has 19 declared refusal probes and 9 controls green. These remain author executions, not own reruns or a full feature profile.

Own artifact hashes/sizes match the final handback:

| Module | Bytes | SHA256 |
| --- | ---: | --- |
| render | 2214157 | `acdec846b0cc6bc63b774ed254f411f982682c0bcab4cf61966aed05766211d0` |
| decode | 16455 | `07cf6db9ba05bd09fb94b9e8be04c390e0ae80a857c7c4ebc19c74fab1ee7aad` |
| video | 2949776 | `96072cba12e6909f6ecea4e2b6f572853588500bcd08844162c905320a928536` |

The actual author size gate exits 1: video 2949776 exceeds the unchanged 2426458 ceiling by 523318 bytes. No rebaseline is authorized or inferred. Render keeps its prior length but has a changed hash, while decode remains byte-identical. The handback separately identifies current baseline builds and superseded provisional video artifacts. Its stripped named-symbol listing does not establish detailed parser-function attribution, and I do not upgrade it to that claim.

Final source video.rs SHA256 `e0c701d9eb8bf92b4cf294ca2f484e7c3a12b169727239082363d6b9b13fb6a5`, glue `f34228d452f45fee8b12d224778cde1e222f92214b326a780e257a48742fbe80`. F-281 build-script reconciliation and subsequent design/size ruling are separately pending. TS adoption/command qualification, actual WebCodecs compatibility/races, release resource proof and full-feature acceptance remain open. This review clears only the bounded source findings.

## Root concurrence

Root Codex accepts this bounded source checkpoint after own native wasm suite, bounded video fixtures, resolved graph check and staged content/prose/unsafe/bindgen guards all returned 0. Executed commands and actual exits are retained in `/private/tmp/S48-F241-root-component-checks/results.json`. This is not a verification receipt or whole-feature approval.

Root also executed the actual missing-parser catalogue snippet and healthy control against the original checker and an in-memory one-line checker defect that admits a missing parser edge. Original negative/control exits were 1/0. Mutant exits were 0/0, causing the negative contract assertion to fail. Restoring the original module returned 1/0, with production source bytes unchanged. Evidence: `/private/tmp/S48-F241-root-graph-checker-mutation.json` and its script. This supplies the checker-defect sensitivity evidence not claimed by the author or independent source reviewer. The first metatest setup used the wrong dataclass field name and was corrected before these results.

The actual video size failure remains open. Before a size ruling, GLM must reconcile the existing F-281 build provider and rebuild/scan the actual video artifact. Standalone render size equality does not mean byte identity. No budget, tolerance, runtime measurement or browser acceptance is supplied here.

Root arithmetic qualification: the author handback calls 638863 bytes the Part10 seam. That is total growth from the recorded 2310913-byte budget, not growth from the actual pre-seam build. Actual pre-seam a8 video is 2336767 bytes, so the wasm seam adds 613009 bytes. Earlier growth is 25854 bytes. The subsequent remap delta must be recorded separately from the 2949776-byte unremapped artifact. These exact baseline identities remain distinct.
