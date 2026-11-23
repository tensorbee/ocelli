# F-241 AC11 sequential-seek source investigation

**Reviewed**: exact frozen union `16f7da1039d12643479b2684ce463021e801fca0`. Read-only source investigation by `/root/review_benchmark_checkpoint`. No tracked edits or native/browser execution.

**Result**: one concrete latent native control-flow defect. It explains the reported false Superseded result without requiring an actual newer request. The exact failed browser iteration was not instrumented at these native branches, so attribution of that particular iteration remains a source-supported explanation to confirm through controlled reproduction. No host-noise attribution is made.

## Defect: the backstop consumes a successful show twice

The current `Waits::after_flush` (`crates/ocelli-wasm/src/video.rs:1777`) calls `record.outcome.take()` at1781. When a target copy has already committed and settled its own waiter before the decoder flush Promise resolves, that call removes the recorded `Ok(())` and returns `FlushVerdict::Settled(Ok(()))`.

The asynchronous backstop (`crates/ocelli-wasm/src/video/video_glue.rs:907`) calls that method, then returns the settled success as its own unit `Ok(())` at921. Its caller `show_until` awaits the backstop at961 and proceeds to the common waiter continuation at988. The already-resolved waiter wakes successfully, but the final `WAITS.take` at990 now finds no recorded outcome. The fallback at991 manufactures `Err(VideoRefusal::Superseded)`.

No second show, source replacement, epoch advance, resize or generation change is needed. This is a valid callback order within one wait:

1. A non-flush plan reaches the bounded backstop and issues a decoder flush.
2. The decoder emits the target. Its copy commits and records `Ok(())`, waking its waiter.
3. The flush Promise continuation runs. `after_flush` consumes that completed result.
4. The backstop returns unit success.
5. The same owning show attempts to consume its result again and receives synthetic Superseded.

When the copy is still in flight at step3, `after_flush` instead returns `AwaitCopy` and consumes nothing. The final take then succeeds once the copy completes. This ordering dependency explains why the same sequential control may pass or fail. It is not evidence that the host is at fault.

The planned-flush path at978-985 returns its `FlushVerdict::Settled(outcome)` directly, so it does not perform the second take. The loss occurs specifically in the non-flush-plan backstop composition. Decoder support/raw-plane success in later controls does not disprove this lifetime defect.

## Public caller and harness checked

AC11 at `packages/core/browser/video.mjs:2828` iterates the deterministic shuffled indices, awaiting each actual `window.__video.setFrame(index)` before checking the physical placeholder and proceeding to the next index. The initial loader at2548-2559 opens the raw MP4 source and does not start cine. Canvas identity waiting does not issue another show. No unrelated interleaving was assumed from the test's setup.

The worker's `show` handler qualifies the source, selects the frame, requalifies after the selection await, then awaits the actual `glue.video_show`. A native zero result is forwarded as a failed `shown` response with its native refusal. The reported sentence is exactly `VideoRefusal::Superseded`'s sentence at `video.rs:197`. Resize publication does not need a second native video_show. The reviewed TypeScript cine retirement guard therefore does not account for the native double-consumption path described above.

Root's receipt `/private/tmp/F241-closure-union-functional-16f7/results.json` identifies stable source hashes, successful Core build and the actual library browser command's own exit1. Its `1.log` shows AC11 sequential shuffled seeks failing with the native sentence while later raw-plane and Part10/DICOMweb controls continue successfully. This receipt was read, not independently rerun.

## Proposed regression and repair choices

Test-only proposal `/private/tmp/F241-flush-outcome-regression.patch` adds three desired-contract controls to the actual native Waits test module, with no replacement implementation:

- Completed own success observed by after_flush/backstop, followed by the owning continuation's final take, must remain success rather than inventing a newer request. The waiter cannot reopen or commit again, and the consuming take remains exactly once.
- A completed own copy refusal retains its original cause and remains settled through flush observation, rather than becoming an empty/reopened wait or a renamed refusal.
- A target received but not yet copied at flush settlement remains AwaitCopy, then its same copy settles and wakes only once.

The patch was prepared against16f7 and has not been compiled or executed by this reviewer. Root owns the native build lease. The other reviewer must independently inspect these proposed tests before their coverage is accepted.

Two production approaches are possible without changing decode planning, tolerances or deadlines:

1. Make after_flush observational for an already settled record, retaining that result until the owning take consumes it. Its existing NoOutput branch already retains its created refusal. This makes the two flush cases consistent and keeps the final take the consuming owner. A cloned refusal may own a String, so review the actual call-path cost honestly rather than claiming a universal allocation-free helper.
2. Return an explicit completed outcome from the backstop and propagate it directly from show_until, reserving the common final take for an AwaitCopy/not-completed result. This can retain destructive after_flush semantics, but requires explicit caller-state distinction and tests of both branches.

The implementation should select one coherent ownership model. Retrying a real sequential request, widening a timeout or ignoring Superseded would hide the defect rather than fix the outcome lifetime.

## Limits

No Cargo, native build, browser/GPU, decoder, encoder, sampler, performance/RSS/HWM acquisition, security/CSP check or broad gate ran. No patient or clinical sidecar was printed. All source reads use the frozen tree for the native functions. No production source was changed. This investigation does not approve later repairs or establish feature acceptance. Root must run a deterministic semantic reproduction, repair in its isolated worktree, obtain independent review and then repeat the applicable functional check.
