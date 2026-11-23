# F-241 private DICOMweb worker wire review, pass 1

Reviewer: Codex /root/review_f241_identity. Author: GLM. **0D / 0S / 0N** for this bounded private CPU/source checkpoint. No public HTTP, actual wasm or browser acceptance is implied.

Reviewed immutable full tree `9a758ff84b47b97a039d7e65e7339bd2659c4f4e` over accepted native checkpoint `b40b354622a55bacf10532b8a4a603edbdccf899` in `/private/tmp/ocelli-s48-f241-dicomweb-identity-glm`. Exactly five paths,568 insertions and3 deletions: video-protocol.ts, video.worker.ts, video.worker.test.ts and new video-dicomweb.ts/test.ts. Read the absolute canonical kind2 pass2 review, task, author receipt and complete immutable delta plus relevant actual worker/bulk definitions. Main video.ts, index.ts, native video/parser and private plan are independently byte-identical. No unrelated product surface is introduced.

## Encoder and native compatibility

`packages/core/src/video-dicomweb.ts:64-135` maps the existing bulk.ts response union correctly: wado-uri-part10 becomes uri, wado-rs-instances becomes rs with its string boundary. Frames/QIDO/other kinds refuse with a static message, with no fallback. Context is constructed field by field with representation and expected.study_uid/series_uid/instance_uid, plus boundary only for RS. It does not copy arbitrary input object keys or inspect/parse MIME, Part10 or DICOM attributes. The private function expects normalized typed identity primitives. Native remains the actual UID/MIME/body authority.

Context UTF8 bytes are bounded1024, body view length33554432 and exact total33555472 before the aggregate envelope allocation. Checked numeric ranges are far below JS integer precision and u32 header limits. The exact16-byte header writes magic0x31525744, version1 and UTF8 context/body byte lengths little endian. The body is copied once using the selected Uint8Array view into the final owned envelope. Prefix/suffix outside a subarray are not copied, and empty bodies remain representable for native refusal. There is no extra whole-body staging copy, public export, dependency or cache.

Own independent cross-language probe in `/private/tmp/S48-F241-wire-review-crosslanguage/` transpiles immutable encoder and unchanged ocelli-error source into scratch ES modules, not authored/dist outputs. Node emission exit0 produced URI129-byte and RS160-byte envelopes from a three-byte body subarray of a five-byte backing buffer and confirmed that backing remains unchanged. The RS context includes a UTF8/quoted synthetic boundary to exercise byte lengths and escaping. An isolated Rust probe linked existing dependencies and the accepted b40 actual splitter, with only splitter visibility changed for access: compile0/run0. It accepted each TS-produced envelope, asserted representation, all three exact expected UIDs and borrowed body[11,22,33]. Exact compiler argv/exits and stdout/stderr are saved in results.json and neighboring logs. The unused preparation stub/function warnings are harness-only.

This is cross-language header/schema compatibility, not a same-helper roundtrip. The tiny bodies are deliberately not DICOM/MIME, and the quoted boundary is only schema input here. No claim of complete response preparation, native install, wasm execution, HTTP acceptance or browser transfer follows.

## Actual worker composition and adjacent sequence

`video-protocol.ts:79-91` adds only the private owned-envelope ArrayBuffer variant. `video.worker.ts:327-341` retains raw route0/UID/BitsStored and instance route1/empty/zero, adding dicomweb route2/empty/zero. The existing bulk hold runs once before the exact five-argument video_open_input call. There is no second allocation transaction, native instance or result channel. Operation-local bytes still feed readOutcome and each reply carries its request's id/intent and actual result-local epoch/metadata or refusal code. No legacy global error/metadata fallback is added.

Independent adjacent case challenged: a slow dicomweb acceptance alongside a faster instance refusal. The unchanged asynchronous worker open body retains each request and its own outcomeBytes across the await, so the faster refusal cannot overwrite the older operation's copied metadata/epoch, and a refused result cannot invent accepted metadata. The new actual-handler CPU test exercises this mixed route with throwing global getters and verifies the own reply ordering/id/intent/outcomes and native argument tuples. A refusal leaves accepted worker association untouched, accepted installation handling remains the existing common path. This does not claim that the mocked resolutions establish actual native support/acceptance ordering or main-thread adoption policy.

The new recording harness snapshots the bulk memory window at native-call time, which meaningfully checks the exact envelope bytes and five arguments rather than only a numeric kind. Its one-call/one-reply checks are sound within the mocked realm. Existing raw/instance tests and malformed/zero-epoch/local-outcome controls are retained. Empty attached malformed envelopes follow the unchanged alloc0/ticket/native authority path, while an encoded empty body still yields a nonempty envelope. Bounds and unsupported kinds are covered separately by encoder controls.

## Errors, lifetimes and test limits

Private encoder refusals use OcelliError InvalidValue with static sentences. VideoControlRefused is not added or imported from video.ts, avoiding a cycle. At this private typed boundary this is not a material public policy change. The later public entry must normalize preparation failures to the approved public method/initial-loader policies and implement their cleanup. No current public error-policy acceptance is claimed.

The raw source view, context text/UTF8 bytes, owned envelope and worker bulk copy are distinct transient owners. Native accepted raw-envelope lifetime remains the reviewed prepare_owned return boundary. This slice does not implement or prove main-thread transfer/detachment, HTTP chunk assembly, ignored-abort concurrent lifetime or combined memory high-water. Bounds are not a memory measurement.

Author evidence records encoder7 plus worker25 tests,32 focused total, the worker count is22 prior plus3 new. The full core count796, typecheck, focused lint and four guards are author executions, not reviewer executions or actual wasm proof. Root independently runs source checks. No Rust suite rerun is required by this unchanged native delta, and none is claimed here. The separate stronger worker fixture/provider union and C1 query declaration must be preserved by root's later complete three-way merge. This tree does not contain C1 and does not establish its preservation.

## Source identities and disposition

SHA-256:

- video-dicomweb.ts: `b7c50927a37b59b622b034d49a947b56f5962955b11c7cfd81aa136bac0a111a`
- video-dicomweb.test.ts: `3296cf5d6145e16cc3fa78c56576df98279b11b65bbad09b851fd19c30884574`
- video-protocol.ts: `41b88c62797aa2522975d79b1da7b4fc318d0f89434eee7ae207e7694a23b08d`
- video.worker.ts: `db96782151d320414e1cfe1e5b858a13d6720bb15a026f68bb33353d599fb604`
- video.worker.test.ts: `1d68466b522b20a28f219c8bef15e5d78f8113bda7445de1984041567b510fa8`

Own git/Python reads, isolated Node emission, scratch Rust compile and probe execution all exited0. No authored checkout/source/index/dist/native-artifact mutation, browser, GPU, measurement, security profile or subagent occurred. Only scratch probe files and this temporary report were written.

Public openDicomweb/loadVideo union, normalization before canvas transfer, initial-ready/HTTP ownership, existing id/intent reservation before fetch and same-id post, transport/native cancellation precedence, actual module and browser controls, artifact budgets, merged provider proof, deferred memory/performance and full F-241 completion remain later obligations. No shortcut fetch-then-public-open or stub public API is present in this slice.

Coordinator disposition: accept the private CPU wire checkpoint at9a758ff8,0D/0S/0N. Root independently completed seven checks with all own exits0 and stable source: full core796, typecheck, focused lint and four scoped guards. Receipt /private/tmp/S48-F241-root-dicomweb-worker-wire-9a758ff8/results.json. The independent Node-to-actual-Rust-splitter probe establishes private codec compatibility only. No public HTTP or actual module/browser claim follows. No canonical product integration, ledger, commit or push.
