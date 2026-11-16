# F-241 held-recovery implementation independent pass 1

Author of repair: Codex `/root/review_f265`. Independent reviewer: Codex `/root/review_f241_identity`. Root owns the separate independent browser sequence.

Disposition: bounded implementation checkpoint clean. **0 D, 0 S, 0 N.** This does not complete F-241, certify integration into current canonical HEAD, or replace the separately allocated browser proof.

## Pinned scope

Reviewed worker `/private/tmp/ocelli-s48-f241`, staged tree `3b3ce80a31f8ab7d79f6b743902c5ff15f6ac166`, against prior checkpoint `5acb1b4f29b02f5faed9fed02e5910050bc0ed51`. The delta consists of the approved plan amendment and four repair paths: Session, video state, video glue, and the browser fixture. Full plan SHA256 is `e8767d0c624b40c82ad4ebe32f87b2e7ba50ecaf17dda40e9d0aff527161fc96`. Worker integration ancestry remains distinct from the current canonical branch.

I read the complete repair diff, relevant real Session selection/commit/clear transitions, decoder reset and plan behavior, pending-copy landing and wait qualification, latest ignored progress handoff, identity record, and the author's baseline/mutant/restored evidence. No source, index, current artifact, or canonical record was changed. No browser, GPU, WASM build, benchmark, or nested agent was used.

## Code assessment

`Session::has_committed_video_frame` requires a nonzero matching stack epoch, the actual current selected index, committed metadata for the same viewport, and a nonempty RGB sample buffer of the exact checked rows × columns × 3 length. Checked multiplication and conversion refuse invalid geometry. The helper reads existing state without allocating or introducing a second cache. Returning the actual Scroll selection to a historical index does not recreate metadata or samples, so stale displayed history cannot satisfy it.

The shared `held_frame_committed` helper also requires the video source's shown index to match and checks conversion to the Session index type. Both Rust held early returns use this same qualified result. A displayed historical bitmap with cleared Session samples therefore falls through to the existing generation, wait retirement, decoder plan/reset, real decode, and commit path. A truly intact committed frame retains the duplicate fast path and the existing republish behavior after a resize publication failure.

The ordinary fallback still retires conflicting pending work through the existing wait generation. The unchanged asynchronous landing boundary requires matching accepted epoch, generation and target, together with the matching wait's commit permission. An older copy cannot restore frame 5 after recovery of frame 0, and its completion/error cannot settle a newer wait. I found no new await between the held qualification and its synchronous branch decision and no bypass of the existing commit predicate.

The new native control follows actual packed Scroll transitions, observes cleared commitment, exercises both held-answer cases and pending wait retirement, recommits through the real landing path, and rejects an old epoch after stack reconfiguration. The browser additions exercise refusal followed by recovery and resize, intact duplicate republish, and stalled old-copy retirement followed by normal advance. The recovery assertion uses actual 64 × 64 worker and DOM pixels, callback history and copy counts. The separate resized publication check compares corresponding actual worker/DOM bitmaps rather than applying an unscaled frame crop to a different extent. The fallback cannot pass merely by showing an all-zero canvas because alpha and frame identity are checked.

## Own checks and evidence attribution

I executed the retained source-qualified native binary directly, without compiling or writing build artifacts:

```text
/private/tmp/S48-F241-codex-held-target/debug/deps/ocelli_wasm-6140207662640a6c --test-threads=1
```

Actual exit 0, 111 passed, 0 failed. Output is `/private/tmp/S48-F241-held-independent-evidence/native-tests.log`. The binary SHA256 is `3e3ca9b7ba14448fb1253aa98f5af86da43cf699114b5944d2e4083feed1247c`. The author's restored native build log identifies this binary with this worker. This is an independent execution of the retained binary, not a newly compiled independent source-to-binary proof.

My identity audit independently recalculated all source/distribution hashes and all three actual WASM sizes/hashes against `/private/tmp/S48-F241-codex-held-final-identity.json` (SHA256 `256c9eea9bfa453af8325251464005172f32382e03a5536e11a11fa8550f0247`). It also ran `git diff --cached --exit-code 3b3ce80a31f8ab7d79f6b743902c5ff15f6ac166 --` and `git diff --exit-code`, both actual exit 0. The retained proof is `/private/tmp/S48-F241-held-independent-evidence/identity-proof.json`. A subsequent independent name-status comparison of both trees exited 0 and confirmed the five-path delta described above.

Author evidence, inspected rather than newly executed by me: 111 native and 692 core tests, original module semantic failure on both added recovery rows, bypassed Session predicate failure in native and browser controls, exact source restoration and fresh artifact build followed by 25 browser checks green, and the root's prior asserting recovery probe now green. These controls distinguish the recovery fix from the original standing browser checks. Author browser success does not stand in for root's separate independent browser run.

## Exact identities and limits

Source SHA256:

| Path | SHA256 |
| --- | --- |
| `crates/ocelli-wasm/src/session.rs` | `75c1b8ef8d7aefe19eaf99689228093765c32fffdac1260494e81ff1cea0c8c6` |
| `crates/ocelli-wasm/src/video.rs` | `fed4c491f056ea163a8bc3ac3a56103b495c16b74426e2aa8b6f941d7834905e` |
| `crates/ocelli-wasm/src/video/video_glue.rs` | `5f261ebf094618d5830abeb17f1c0ca1cc643f784d8cbdcec4d3009e19329735` |
| `packages/core/browser/video.mjs` | `087b0be7a74a398de6d3dc3e86ea111f7a416b7f519907663eb72b86b3c05a19` |

Actual module identities:

| Module | Bytes | SHA256 |
| --- | ---: | --- |
| main render | 2214157 | `5c1c4b01fac58cf6a53870ca5b3e68107360153600754118e31568c4d8e7512d` |
| decode | 16455 | `07cf6db9ba05bd09fb94b9e8be04c390e0ae80a857c7c4ebc19c74fab1ee7aad` |
| video | 2341536 | `3ff1682e8afa8fad2d3798de23772cdfb120584e3b8790a8a33d4d014bbd6f06` |

Video grew by 555 bytes from the recorded prior module. Main render has unchanged byte length but a changed hash, so it is not byte-identical. Decode has the same byte length and SHA256. Common closure effects are thus measured and explicitly bounded, with no assumption of zero impact. Distribution hashes also match the author identity record. No acceptance claim is made for outstanding whole-feature integration, performance/profile work, or resource-dependent checks.
