# F-241 kind2 strict-schema repair review, pass 2

Reviewer: Codex /root/review_f241_identity. Author: GLM. **0D / 0S / 0N** after the receipt-only follow-up below. D1 and N1 close at this native source/evidence boundary. This is not actual wasm/HTTP/browser or whole-feature acceptance.

Reviewed immutable full tree `b40b354622a55bacf10532b8a4a603edbdccf899` against `90e19ccdca56b31682fdca64cf2f2db3e48f3d55`. Exactly two changed paths,103 insertions and1 deletion: `crates/ocelli-wasm/src/video/dicomweb_input.rs` and focused tests in `crates/ocelli-wasm/src/video.rs`. Final parser SHA-256 `9c37cfe036bc0f0ddd97f28cf3e2d2718f76659c863efe6aff0066ed2aeba3f7`. Final video.rs SHA-256 `1ab44cc4899a25729285920cb48cd9d2659beb2651afc0920fcae1d2458c350e`.

Read the absolute canonical previous kind2 review and own previous temporary report, complete immutable delta, corrected component receipt, raw RED log and fresh focused GLM execution log. Private approved plan remains d266d42ab2279c4f09073f8a8af9476a3144375b3e927f870dd98404dc6d3213. Glue, Cargo.toml, lock, graph checker and private plan are independently byte-identical across this delta.

## D1 closure and adjacent duplicate-key defense

At `video/dicomweb_input.rs:212-234`, the new Value inspection runs only after the existing checked envelope lengths/context1024-byte cap and slices. It requires an object at the root, a string representation and an object expected. All three previously accepted forbidden shapes therefore refuse with the static context-schema sentence. The temporary is explicitly dropped before the original typed `serde_json::from_slice(context)` reads the ORIGINAL RAW bytes. There is no from_value, normalized JSON replacement or changed authoritative typed reader.

This ordering preserves duplicate/unknown-field and null-boundary refusal rather than silently trusting a Value map that collapses duplicates. An adjacent sequence challenged independently is duplicate outer representation with identical URI values, duplicate nested study UID and duplicate RS boundary: these pass the shallow shape requirement but must still fail the subsequent raw typed read. They do. Escaped/alternate duplicate-key contents are not a new policy or broad parser claim here.

Own isolated probe at `/private/tmp/S48-F241-kind2-schema-review-probe/` copies the exact frozen adapter and changes only split_envelope visibility for access. The surrounding refusal enum and unused preparation stub remain scratch harness code. Existing pinned serde/serde_json/ocelli_dicom rlibs are linked without modifying/rebuilding the authored checkout. Exact compiler argv and own exits are recorded in results.json, compile stdout/stderr and run stdout/stderr. Compile0, run0. Both legal URI and RS splitter controls accept. Representation object, expected array and root array all refuse the intended schema class. All three duplicate-key cases also refuse that class. This executes the real splitter and derives, not a full valid-body composition, actual wasm ABI, Session install or HTTP transaction.

New permanent tests at video.rs5959 onward run all three forbidden forms through actual prepare_owned over the valid conformant video body. The second function also runs outer representation/nested UID/RS boundary duplicates over valid bodies. Existing legal URI/RS preparation/demux60-frame controls remain unchanged. The author reports138 total native video tests,136 prior plus2 new functions. Source inspection does not substitute for the separate root/native execution.

The additional Value is an explicitly bounded temporary within the1024-byte context and drops before typed/context/composer work. On shape failure it drops on return. The body remains borrowed from the original owned envelope. No body-splitting copy, duplicate DICOM parse, new retained cache, budget or HWM acceptance is introduced. This bounded allocation is not a combined-memory proof.

All previously reviewed claim-once-before-kind/auxiliary validation, no-intent-on-foreign/replay, operation-local result, last-accepted-source retention, UID/MIME/File Meta/part-syntax authority, old0/1 input routing and static error-policy reasoning remains on unchanged source. C1 query declaration is still absent from this provider tree and remains an explicit complete-provider merge obligation.

## N1: semantic RED cargo exit is101, not1

`/private/tmp/f241-kind2-schema-repair-record.md` describes the genuine RED as exit1. The focused author log `/private/tmp/S48-F241-kind2-schema-focused-GLM.log:1116-1128` distinguishes two commands:

- First command incorrectly passed two Cargo TESTNAME arguments, returned1 and produced an unexpected-argument setup failure.
- Corrected command used the common `over_a_valid_body` filter, returned101, and ran both new tests. The raw final RED log shows duplicate control passing and the shape test failing at the intended representation-object assertion, left None versus expected Instance schema refusal,136 filtered.

The final raw RED is meaningful old-source acceptance over the valid body. Its actual Cargo exit is101. Correct the repair receipt and matching progress/prior-receipt addendum exit labels, retaining the setup attempt as uncredited history. Do not call the setup exit1 the semantic RED or infer an unshown wrapper1. The genuine failure remains valid evidence after this factual correction.

## Evidence limits

Own work was immutable git source/hash comparison, receipt/log inspection and the isolated splitter probe, all own commands exit0. No authored-checkout tests/build artifacts were run or changed. The author records native/default/wasm32 checks and scoped guards green and restored full138. Root's unique10-check result path is separate ongoing evidence and is not claimed as completed by this review. No browser, actual wasm module, HTTP, measurement, security profile, source/index/canonical edit or subagent occurred.

Later obligations remain actual five-argument owned/foreign/kind2 module controls, matching TS/core/worker transport, HTTP/startup/abort lifecycle, actual browser identities and races, complete-provider integration including C1, unchanged artifact budgets, deferred combined-memory/performance acceptance and whole-feature completion.

## Receipt-only follow-up: N1 closed

Verified the appended “Coordinator RED exit qualification” in the repair receipt, original kind2 receipt and worker ignored F-241 progress. All three explicitly revoke semantic RED exit1, identify the meaningful corrected Cargo invocation at focused log1127-1128 as exit101, and retain the invalid two-filter invocation at1116-1117 as uncredited setup exit1. This agrees with the previously inspected raw execution log and intended assertion failure. Historical text is preserved with an explicit overriding qualification.

The parser and video.rs working bytes independently still match immutable b40b3546 and the SHA-256 values above. Root's unique final result JSON now records all10 own-exit0 checks with stable sources. These are root executions, not additional reviewer tests. Only this temporary report was updated. Final scoped disposition is0D/0S/0N, with all runtime/module/HTTP/browser/memory and integration limits above retained.

Coordinator disposition: native kind2 source checkpoint accepted atb40b3546,0D/0S/0N. Root completed ten direct scoped checks with unchanged source and unchanged glue/manifest/lock/checker bytes. Receipt /private/tmp/S48-F241-root-kind2-schema-repair-b40b3546/results.json. These are native tests and wasm32 compilation only. Actual module, public transport, HTTP, browser, final size and deferred runtime memory/performance obligations remain open. No complete-feature integration, ledger, commit or push.
