# F-265 remote stage kind design review, pass 1

Result for the original draft: 1 defect, 0 smells, 0 nitpicks. The coordinator corrected D1 during review. See the separate pass 2 report for the corrected document identity and disposition.

Reviewed original `/private/tmp/F265-remote-stage-kind-clarification.md` against F-265 Scope6/AC22 and immutable existing provider tree `ac5bc856f8dc388ac000d22b9a1acb2219764653`. Original text opened with `The existing stage_body success remains1`. The initial SHA-256, reconstructed by reversing the coordinator's sole sentence correction in the current document, is `2baff0637b9fae4dc23e02fe50cc7cc316d7f0d78da627b8b763c32cf267adce`. This is explicitly a reconstructed original identity, not an original file-hash acquisition.

## D1. Image stage result is not a fixed1

Frozen `crates/ocelli-wasm/src/remote.rs` stage_body returns `Ok(frames)` after preparing the image. Its export forwards that result. `examples/folder-viewer/src/decode-worker.js:655-678` consumes it as the declared source frame count. The draft's general fixed1 statement would contradict existing multiframe images and F-202 frame navigation.

State instead that image stage_body retains its declared frame-count result, while successful waveform stage_body returns1 for the single kept waveform record. Keep the new private stage_kind scalar0/1 distinct from either result and from the existing76-byte image facts kind. The coordinator accepted and applied this correction before product authoring.

No product edits, builds, tests, native/browser/security/measurement/GLM execution or nested agents. Only this requested report was written.
