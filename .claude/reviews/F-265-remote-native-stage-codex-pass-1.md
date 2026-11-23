# F-265 remote native stage independent review

Result: 0 defects, 0 smells, 0 nitpicks. Approvable as the bounded native stage component. Worker routing, remote rendering and actual transfer acceptance remain open.

Reviewed frozen tree `3da57e5ab7e6085cfbbb2d9eff0321cbdfe9cf29` over `92ef3b6a48657d3dc4c188893b7aa1da47ec819c`, exclusively these four component paths:

| Path | Frozen blob |
| --- | --- |
| `crates/ocelli-wasm/src/remote.rs` | `5bee02ec5a14bf35fb63ab3aeaec37ee38ff6c25` |
| `crates/ocelli-wasm/src/remote_waveform.rs` | `9db70e975ec4bfc8b8d3a96e33949811f9d01d93` |
| `crates/ocelli-wasm/src/lib.rs` | `e7fcbcd5dd77617d0831e6dbf60e98d1d19033cc` |
| `crates/ocelli-wasm/tests/remote_waveform.rs` | `b74255aaf8588cfa32c5fcdab7be93c0bcdbad17` |

The whole frozen tree additionally includes a separately authored browser delta. It is outside this native component review. Read the handoff and `/private/tmp/F265-remote-native-stage-checks/results.json`. Authority is approved F-265 Scope6/AC22 and stage-kind clarification SHA-256 `db21cf434c457c7eb088c77430a7d4363d62d9228a5875b1453f2c392f1a0dfa`.

## Retention and preparation

The exclusive StagedSource enum holds either a boxed existing image Staged or a StagedWaveform containing exactly record Vec and ExpectedInstanceIdentity. The concrete image box keeps enum size bounded and does not duplicate sample buffers. The waveform variant retains no ParsedDicom, projected metadata, calibrated vector, body, boundary, codec or image cache. Native hosts borrow the retained record directly, with an opaque nonzero pointer token rather than a duplicate test buffer. Actual wasm returns the owned vector address.

The waveform branch occurs after existing ticket/length validation, bounded parse and requested-identity proof, before any image metadata/dimension preparation. Classification calls the shared waveform class registry. The shared reader and writer run once, with the actual bounded parse count converted to NonZeroU32 and included in WFM1. The returned record length and capacity are checked against MAX_STAGED_BYTES. The helper's temporary calibrated vector drops before returning the record owner. The caller drops ParsedDicom and response kind/boundary and removes the body slot before either publishing that owner or returning its reader/writer refusal.

Image stage success still returns its declared frame count. Waveform success returns1. The new kind getter returns0/1 from the enum, or staged when absent, independently of the unchanged image facts kind and76-byte ABI. Preset catalogues are empty for waveform. New exports use the existing single thread-local route in remote.rs and the decode-only module gate, with no second state owner.

## Lifecycle and getters

Alloc explicitly refuses while either source variant is held, including waveform whose body slot has already been dropped. Duplicate stage checks the held source before requiring a slot, so it preserves the waveform record without a second parse or body allocation. Foreign ticket/length never adopts a source. Wrong expected identity at the record getter refuses while retaining the proven current record. Release takes source and slot and resets route parse count, returning1 when either existed and0 on the second call.

Waveform length is requalified against the exact retained UID triple with no parse/write/allocation. Empty and image state return waveform-none. Pointer and native byte borrowing select only the current waveform variant and become0/empty after release or on image. The pointer belongs to that retained record, not a separate readiness claim following a failed identity getter. Caller integration must read length successfully and use a fresh wasm memory view before copying.

All image-only getters explicitly select Image. Existing sample_ptr, facts_ptr, sample_kind and new retain their const signatures. Aspect readiness still clears on relevant image attempts and never exposes a waveform's previous image wire. Image decode/cache/preset math is unchanged. The route's outer parse counter mirrors the successful source's actual stage parse and reports0 without a held source. The image facts continue using the original image count field.

## Controls and evidence scope

The new synthetic fixture deliberately omits image dimensions and PixelData. Its two channels are interleaved1000/7/negative500/negative9 at input. Shared calibration `stored*.001*2-1.5` gives positive.5/negative2.5mV, while uncalibrated7/negative9 remains raw. The asserted channel-major little-endian float words `.5,-2.5,7,-9` and header parseCount1 are independent literal golds. No full clinical IOD claim is made.

Controls distinguish repeated getter/duplicate no-reparse, wrong UID retention, release1/0, body-ticket retirement, alloc blocking, foreign ticket preservation, classified-but-unadmitted waveform refusal, reader refusal followed by valid image or waveform retry, and repeated image/waveform transitions preserving ordinary CT preset/aspect/facts behavior. The aggregate-size check is supplementary to source inspection of the exact two fields, not independent proof that arbitrary hidden ownership is impossible.

Author receipts attribute eight direct checks with exit0, including19 focused integration executions and two filtered unit executions. Native/decode wasm32 compile and clippy checks are compile evidence, not release size or runtime evidence. The fixture Content-Location setup failures and initial clippy failure remain identified honestly in the handoff. This reviewer did not execute any check.

The existing decode worker is not yet compatible with this branch: after a native waveform reader refusal it must clear its stale JS ticket even though native already dropped the slot, and it needs the waveform error vocabulary and native kind routing. These are explicit next-component obligations, not defects in the approved native cleanup contract. The current component does not claim workers, page, transferred WFM1, remote ECG canvas or whole AC22 acceptance.

Read-only frozen Git source and receipt review. No product/worktree/index edits, builds, tests, native/browser/security/performance/measurement/GLM execution or nested agents. Only this review report was written.
