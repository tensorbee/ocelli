# F-241 held recovery amendment independent design review pass 1

Date: 2026-11-15. Amendment author: root Codex. Reviewer: Codex worker
/root/review_f241_identity. **0 defects, 0 smells, 0 nitpicks.** Approved
for implementation as a bounded private recovery design. This does not clear
the pass-15 implementation defect or any whole-feature acceptance criterion.

## Exact scope and provenance

Worker `/private/tmp/ocelli-s48-f241` plan SHA-256:
`e8767d0c624b40c82ad4ebe32f87b2e7ba50ecaf17dda40e9d0aff527161fc96`.
The indexed prior plan SHA-256 is
`6be4ad1905099ed8d8adf29191dd00528b00e3da06b294ae3c436806b7abac47`.
The complete old indexed bytes are an unchanged prefix of the amended plan.
Only the new final Lead clarification after consumer checkpoint pass 15 is
an unstaged worker change.

Inputs read: root's complete canonical consumer pass-15 review, the full new
clarification and surrounding accepted recovery/publication contracts, root's
asserting reproduction and log, actual Rust video bridge/policy and Session
transitions, TypeScript worker selection/publication/resize consumers, and
relevant HLD concurrency, core/boundary and worker contracts. The current
implementation checkpoint remains staged tree
`5acb1b4f29b02f5faed9fed02e5910050bc0ed51` as identified by root.

The root browser reproduction and standing 22-check run are prior root runtime
evidence. No browser, test, build or measurement was executed in this design
review. The root log's failing assertion is not treated as an independent
runtime execution by this reviewer.

## Actual transition and the two shortcuts

The worker selects through the real copied Session state and Scroll command
before calling video_show. `Session::apply_commands`, session.rs lines 664
through 672, compares the actual prior and resulting selected indices and
calls clear_selected_source on a change. That clears last_meta, last_frame
and stored_samples, and marks loading. The decoder's separate shown record
is not Session commitment.

The current Rust bridge's show function first obtains a valid source plan,
then computes shown_now from video.shown. Its held_frame_answers return and
its subsequent shown_now retire-and-return branch, video_glue.rs lines 546
through 553, both return success without checking real Session commitment.
The normal path increments the generation, captures the accepted source epoch,
retires older waits, queues the existing plan and ultimately lands through
commit_selected_frame. That commit checks current stack epoch and selection.
For an already emitted target, VideoSource::plan selects the existing reset
route, so normal recovery can re-decode instead of relying on a retained frame.

The amendment correctly qualifies both shortcuts, not merely the first helper.
A true held answer must belong to the current accepted source and actual
selection and have the Session's committed samples available. When Scroll has
cleared them, the existing plan/decode/commit route restores the actual source.
A historical shown index or invented policy flag alone is insufficient.

The no-resize direct-return positive control is appropriately distinct. It
establishes that the old accepted bitmap remains usable before a changed
resize, not that Session commitment survived Scroll. The amendment does not
reinterpret that positive outcome as a commit proof or change Scroll's
invalidation semantics.

## Ownership, geometry and scope

Recovery retains generation and source-epoch qualification. The design requires
both the ordinary no-outstanding shortcut and the return-to-shown case while a
conflicting copy is pending. The older choice must settle by its own superseded
refusal, and late copy completion must not commit into the recovered frame.
This is compatible with existing Waits retirement and land_copy's live
source/target/generation plus own-wait checks. Duplicate requests with intact
commitment retain their fast behavior.

The controls preserve the original sample-5 copy refusal and changed-resize
null presentation before asserting sample-0 recovery. They wait for the actual
publication and DOM extent, and use the known 64 by 64 identity expectation.
Returning to that extent is explicitly allowed. Thus successful recovery is not
silently defined as scaling a frame-code reader onto an incompatible 128 or
48 pixel geometry, nor as observing an old compositor image.

The private Session inspection seam is an implementation choice within the
existing Rust source. The design requires real state and identity, not a second
cache, copied frame-sized vector, retained VideoFrame, shell reconstruction or
new exported wasm API. It changes no refusal registry, public option, pixel
arithmetic, tolerance, selection protocol or budget. The existing video-worker
ownership contract and HLD boundary direction remain intact.

## Required proof remains prospective

The proposed native control exercises the real Scroll invalidation transition
and real Session commitment before the held policy decision. The public control
then exercises the production VideoSource and worker, the named refusal,
changed resize, recovery callback and actual pixels. Both fast paths have
explicit coverage requirements. Prior source must fail the new assertions,
repaired source must pass, and bypassing the commitment qualification must fail
before exact restoration. Existing ownership, source replacement, epoch,
forward/inverse publication ordering, copy lifetime, crop and failed-blit
controls remain required.

A changed Rust bridge requires a rebuilt separate video wasm module for actual
acceptance. Module bytes and hashes, plus common render/decode source impact,
must be reported. The amendment expressly rejects an assumed zero shared cost
or budget adjustment. Build/browser grants remain separately coordinated.
These obligations are not discharged by this design approval or by the older
unchanged module's standing browser results.

## Disposition

Proceed with the bounded implementation and permanent controls. No material
ambiguity needs another operator choice. Root's pass-15 defect remains open
until actual repaired native and public-consumer evidence, module identity/size
and independent implementation review establish closure. Full story, corpus,
benchmark, folder-viewer and final verification acceptance remain open.

This review wrote only this temporary report. No product, plan, source, index
or canonical report was edited. No test, GPU/browser action, decoder build,
GLM invocation or nested agent was used.
