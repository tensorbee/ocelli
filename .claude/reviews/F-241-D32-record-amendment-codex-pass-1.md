# F-241 D-32 record amendment, independent pass 1

Date: 2026-11-15. Author: coordinator Codex. Reviewer: independent Codex agent review_f265.

Disposition: changes required to distinguish the approved obligation from completed implementation and acceptance. Counts: 1 defect, 0 smells, 0 nitpicks. No new operator question is needed. This is a D-32 record amendment review only. D-35, F-202's approved amendment and F-241 whole-story acceptance are excluded.

## Reviewed identities

Canonical `docs/hld/DEVIATIONS.md` SHA-256: `09535a7882122c80cbe19fb21d6a7279413f719105153ce9477faa1a55b837d8`. Reviewed the staged D-32 diff against `bcb40b67`, not the different D-32 text in the worker worktree.

Frozen F-241 source worktree: `/private/tmp/ocelli-s48-f241`, HEAD `091c85ad86d4faa1a208f84feda3651bb804b278`. The coordinator supplied checkpoint index tree `1f6a2ca8d33268a93b18ba94f3e77758533fecac`. Read-only diff inspection found no unstaged product differences and the expected 22 staged paths. This review pins the actual relevant file bytes below rather than claiming a newly recomputed tree identity.

| Source | SHA-256 |
| --- | --- |
| Worker approved `.claude/plans/F-241-design.md` | `4d2a80545796b93928f3b15b1924bcfb269ecd01b93355f4ea6b7b88738dee44` |
| Worker `crates/ocelli-wasm/src/video.rs` | `2082ea08337edadd47618fc89008868b62822e974ea0db03ca404888d931e7ca` |
| Worker `crates/ocelli-wasm/src/video/video_glue.rs` | `b7745c549a5744145c8cb66b1a76797078a90b509d2be6d680c2e9415e7cdea4` |
| Worker `packages/core/src/video.worker.ts` | `d47d8d5a3323473ca8a9e8b8a9b26cc8f0f7321301f85fe48e364b38d1940596` |
| Canonical `.claude/reviews/F-241-consumer-codex-pass-11.md` | `0294d001ca27934b1b06d191a65373c89e74b508d4f26ede8484ef68874c1923` |

## Defect 1: present-tense closure claim overstates the unfixed checkpoint

Canonical D-32 at line 49 says: “The frame is closed in a `finally` after copy settlement, including rejection and synchronous throw.” Its reason also says AC26 tests closure after the asynchronous copy settles or throws. The row gives no explicit pending-repair or pending-acceptance qualification.

The selected lifetime is the correct approved requirement. It is not currently true for all the named failure paths. Frozen `video_glue.rs:322` closes the frame only after `copy_frame_inner(frame).await` returns. Inside that function, lines 337 to 343 invoke `copy_to_with_buffer_source` through a non-caught JavaScript call before awaiting its Promise. A synchronous invocation throw can escape without returning through the close. A rejected Promise does return a Rust error and reaches the outer close, which is why rejection coverage cannot establish throw coverage.

This is the known present-on-base pass 11 D10, not a newly introduced implementation defect or a fresh reproduction in this review. The independent actual-consumer browser probe recorded in pass 11 retained the first frame after a planted synchronous copyTo throw and observed `closed:false`, format NV12 and width 64 after setFrame(0) refused through worker.onerror. The author checkpoint has not repaired that bridge. Pass 11's separate rejection baseline passed.

Required record repair: explicitly state this is the approved required lifetime and cleanup obligation. State that synchronous-invocation-throw cleanup and its AC26 acceptance remain pending under pass 11 D10 until the implementation repair and discriminating control pass. Express AC26 as what must be demonstrated, not completed acceptance. Preserve closure in the copy's settlement continuation before `land_copy`, including rejection and invocation throw, and preserve valid-next-show recovery as acceptance work. Do not weaken the requirement to whatever the current implementation happens to do.

This is factual record reconciliation, not a new scope or operator decision. It does not require another deviation or numerical tolerance.

## Supported contract alignment

The amendment correctly replaces the obsolete core-allocated destination and callback-same-task description with the asynchronous worker-local route selected by the approved worker plan's R7, R8 and Q4. The later converted-RGB amendment adds a presentation seam without changing this copy ownership contract.

Actual source supports these distinctions:

- `CopiedFrame` holds a transient worker-local ArrayBuffer. `copy_frame_inner` creates it before calling copyTo and awaits the resulting Promise. It does not hand a wasm-memory view to the asynchronous browser operation.
- `copy_frame` closes the selected frame after the await returns, on ordinary success or Rust-returned refusal. Nonselected outputs close directly in `on_output`. The synchronous-JavaScript throw gap is the defect above.
- `on_output` calls `land_copy` only after the copy returns successfully and after frame closure. `land_copy` checks live generation and outcome and runs the copy/commit synchronously. Its Uint8Array is built over the transient buffer, and `copy_to(slot)` performs the synchronous transfer into core-owned memory. There is no await holding a wasm view in this stretch.
- Superseded or refused copies can be dropped without landing. Releasing the transient buffer is an ownership/reference-lifetime statement, not proof of synchronous browser garbage collection or physical memory reclamation.
- The worker posts status, metadata and event-ring information rather than the VideoFrame or decoded planes. This source inspection agrees with the bounded main-thread probe recorded in pass 11. It does not establish every not-yet-built folder consumer or all required codec/browser families.

The amended row should retain those supported facts and the full required cleanup behavior, while marking the known unfixed path and acceptance as pending. No evidence is supplied here that the complete F-241 API, folder consumer, all browser families or whole story is done.

## Verification boundary

This pass inspected the staged canonical D-32 diff, worker approved plan and amendments, copy_frame, copy_frame_inner, on_output, land_copy, worker message route and prior independent evidence. No browser, GPU, tests, builds, timings or new mutation probe ran. The known leak evidence is explicitly carried from pass 11.

While attempting to identify the frozen checkpoint tree, the reviewer mistakenly requested `git write-tree`. It failed with exit 128 because the sandbox denied creation of the worktree index.lock. No index or product change occurred, and no tree hash was derived from that failed command. Subsequent inspection used read-only operations. A first source search also used an incorrect video_glue path and exited 2 before the correct nested path was inspected. Neither failed command is represented as passing verification.

Only this report was written. No staging, commit, author-source edit or delegation occurred. No patient data, F-273 plan or prohibited source was accessed.
