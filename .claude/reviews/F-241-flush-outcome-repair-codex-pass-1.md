# F-241 flush outcome repair, independent review

Result: 0 defects, 0 smells, 0 nitpicks within this repair.

Reviewed frozen native tree 4ca204473e1b2e23a6cc460ad07dfb34d52fc4c5 against 0d02d17a387245559a3719ee0d983eb92b8a9fb7 in /private/tmp/ocelli-s48-f241-closure-fixes. The only changed path is crates/ocelli-wasm/src/video.rs, SHA256 97c679f844557a1fc056d2f30ddc8b50d61f7e72f25e9a5b28faa8aa55b75a62. The caller glue is unchanged, SHA256 d37d87616faee94a3c714997e7faa38f15ec4ce191e460b58cc9ba77ff6c4d58. Exact identities are /private/tmp/F241-flush-outcome-repair-reviewed-hashes.json.

Production author: Codex root. Regression author: Codex review_benchmark_checkpoint, three-case patch SHA256 53212435a29b1f3fec01b8e4aede9956af2fdd4de64a8bfc4d546ce77862b5fb. Root applied and formatted those tests with the production repair. Reviewer: Codex folder_browser_harness. I authored none of this changed source or these tests. This review is independent of my earlier frontend repair authorship.

The failure mechanism is confirmed by following both real callers. Waits::after_flush at1778 used to consume a completed outcome with take(). For an unplanned backstop flush whose callback settled first, backstop returned unit success, then show_until awaited its already-resolved waiter and attempted the owning take() at video_glue.rs:989. The record now contained no outcome, causing an invented Superseded result. More seriously, consuming the completion made may_commit and has_outstanding treat that same completed record as live again before its owner removed it.

The repair observes record.outcome.clone() instead. It preserves the original result until the actual consuming take(), or until the show task removes the record on its direct return path. A cloned successful unit result allocates no pixel storage. A refusal retains its own code and message. There is no new epoch, generation, resolver, publication, source-adoption or wake behavior.

Both flush routes were checked:

- Backstop success can observe a copy already settled during flush, return Ok, then let the owning show consume the same success once. Observation no longer reopens the completion or permits another commit.
- Backstop refusal still returns its own refusal through the existing early error path. The record retains its settled state until outer show cleanup. It is never renamed to Superseded simply because the result was observed.
- Planned flush still returns an already settled result directly, while a received target whose copy is pending returns AwaitCopy and waits for its original resolver. The outer show task removes its own record after show_until returns.
- NoOutput settlement, missing-record supersession, source-qualified lookup and subsequent release/replacement behavior remain unchanged. A target that never arrived cannot gain late commit permission.

The two completed-result tests use the real Waits implementation with labelled wake handles. The success case reproduces the backstop match followed by the owning consumer's take. Both completed cases check may_commit=false and has_outstanding=false after observation, preserve the original result and require the second consuming take to return None. The refusal case checks retained state directly, rather than claiming to execute the browser glue's early-return path. The adjacent test observes AwaitCopy before copy settlement, then checks a single wake, successful consumption and no second result. These are native helper/caller-order compositions, not direct executions of the wasm-only JS Promise/flush functions.

Actual old-source evidence was inspected at /private/tmp/F241-flush-outcome-old-source-RED/results.json and test.log. The selected two completed-result cases returned101 and failed at the intended reopened-completion assertions, not setup or compilation. Root's repaired receipts at /private/tmp/F241-flush-outcome-repaired report227 video-worker library tests passed,0 failed, clippy own0 and wasm-video release build own0. Those commands were executed by root, not rerun in this lane.

Executed here: bounded read-only source and frozen-byte assertions, own0. The actual final video.rs matches its frozen object, after_flush observes without take, take remains the designated consumer, and the glue, MP4 scan, renderer and Session files match their previously reviewed native baseline. No tracked edit, Cargo invocation, browser/GPU acquisition, security/CSP command, encoding or measurement was performed.

This closes the source repair and test review only. The earlier real Chrome AC11 failure remains a failed runtime observation until the repaired rebuilt artifact is rerun. No browser pass, complete feature acceptance, benchmark figure or sprint completion is supplied by this source verdict.
