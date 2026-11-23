# F-265 local HTTP provider independent source review, pass1

Root-authored frozen full tree **c133422d4c28c4fbeba4aeaa08a8e0813c482598** over reviewed discovery/exportd48d989be40c2820daccb5ad8fceb402c3565fc1 in `/private/tmp/ocelli-s48-f265-glm`. Read the exact four-file delta and existing BodyCharge/BodyHome, scheduler, held-reader/source-lease and Reply delivery paths. Reviewer did not author this component. No execution, tests, native/browser/GPU, measurements, security work, product/index edits, GLM or subagents by this reviewer.

**0 defects, 0 smaller issues, 0 nitpicks** within this bounded local HTTP source component. The new page/remote HTTP clients and final feature acceptance remain open.

## Shared provider and result ownership

The new native-only module parses once, calls the existing strict waveform reader, drops the parsed object, then borrows the accepted calibrated vector into the shared WFM1 writer with parse_countNone. No duplicate calibration, parser, serializer or full sample-vector copy is added. Logical f32 payload charge is established while the accepted vector is live. Successful output receives an actual Vec-capacity delivery charge before the vector/sample charge is released. On any failure, Rust local ownership drops parsed/sample/output buffers and any established charge. These are logical payload/capacity counters, not total parser/header peak allocation or measured RSS/HWM.

The HTTP reply moves output bytes into Reply.body and its charge into the existing boxed owner slot. ReplyOwner::Body replaces the prior Json variant name with the same charge payload. Stream(SourceLease) and UnsupportedMatrix retain their exact roles, and Reply.bytes still borrows streams only for Stream, otherwise returning the owned body. No extra Option field or new owner framework is added. The video field/type/variant renames are mechanical across constructors, header checks and delivery. No residual old owner reference remains.

The delivery owner remains in Reply while the socket write executes. A successful close/next iteration or write-error unwinding drops it. Body bytes are not detached from their charge when returned by waveform_reply. A slow client therefore retains the output charge without retaining a decode permit. New errors use existing waveform code/string mapping and static framing refusal. Reader class text is the reviewed static public class identifier, and structural count errors do not echo labels, sample values or requested file identifiers.

## Direct, scheduled and held lifetimes

An id plus nonempty body refuses400/header before acquiring a held reader, retires the owned request body through the existing home pattern and leaves the held id usable. A missing held id returns410. Body-form direct requests borrow their body during preparation and retire it before returning. The surrounding BodyCharge is released by the unchanged connection path after route completion, while the separate output owner survives through delivery.

Scheduled body requests retain BodyCharge while waiting for a decode permit. Peer-closed/no-permit exits retire the body. Once admitted, BodyHome moves the one body Vec into the worker closure and retires it to its allocation worker on drop. Scheduler send/receive failure paths drop captured jobs/results through existing call_worker ownership. No body clone or source-open intent is introduced. Permit drop happens before HTTP writing.

Held PostedBytes are cloned as an Arc and conservatively capacity-charged for the request's entire wait/work lifetime. Cache eviction or forget cannot invalidate that already acquired borrow. Prepared metadata instead carries its existing SourceLease, so the extra local source charge is empty rather than double-building another lease. Both reader and source charge move into the scheduled closure and drop after preparation or on failure. No later cache lookup or resurrection occurs. The non-scheduled path explicitly drops the same owners before returning the result. A subsequent request after forget sees410, while an already acquired request may complete from its own source borrow. Page generation/adoption policy is a later consumer obligation.

An adjacent failure combination traced source-only: a held posted object that parses but is not an admitted waveform returns a reader error while its Arc/capacity owner is still held through preparation. the closure then drops both before returning400. No output owner is installed, request-local charge returns to baseline and the cached original is not removed. This distinguishes input-source retention from output-delivery lifetime without claiming an executed concurrent race.

## Functional controls and honest limits

The two actual TCP tests exercise body and held records under direct and scheduled viewers, compare literal calibrated payload bytes, verify discovered waveform metadata, source headers, id/body400, valid held retry, forget200/next410 and valid body retry. Malformed input yields waveform-record and an actual ordinary synthetic image yields waveform-class before valid retry. After each joined server request, inflight is checked zero. Cache bytes are separate and can remain live after that counter reaches zero, so this is not proof that all process memory is freed.

Two provider tests assert output-capacity charge survives until the returned record drops and returns to zero, plus malformed/image refusal and valid retry. Literal payload values independently remain0.5,-2.5,7,-9 in channel-major LE order. Header serialization/local parseCount absence remain the shared writer's reviewed obligations, not a new route-local serializer.

These tests are sequential successful/refusal/delivery controls. They do not establish timed peer death, worker crash or concurrent eviction during a running decode. Those branches were checked by the concrete existing RAII source paths here. No test or source comment is accepted as a measured allocation, latency, RSS or HWM result.

Root receipt `/private/tmp/F265-root-waveform-http-owner-checks/results.json` records both TCP tests, both provider controls, crate check/clippy and owned formatting own0. Earlier wrong forget-header/missing-semicolon fixture errors and the initial enlarged-Reply clippy101 remain failed historical attempts. Reusing the existing boxed owner fixes the shape without a lint relaxation. These are inspected root-author receipts, not independent reviewer executions or an unfiltered folder-lib pass.

Exactly the new waveform module, native lib module registration, PostedBytes.capacity visibility and serve routing/owner/tests change. No public JS API, reader/writer math, page, remote decode stage or renderer worker implementation is added. Actual browser, controller cancellation/adoption, cross-target/artifact and final feature inventory remain separate acceptance.

Immutable SHA256 values:

- `examples/folder-viewer/src/held.rs`: `73622c41e08ba80624f0b2dc4f0c8dc4f6e782a6f9ccd210d400494dc0a470de`.
- `examples/folder-viewer/src/lib.rs`: `767ca7d89a08f796fbe6d0c3d5387153428b1e911e9bf9541e83edb90b802df3`.
- `examples/folder-viewer/src/serve.rs`: `1a01afe5c8cc0f8fab49e85818966a39b5d40b038209380766cdb0ff8c390027`.
- `examples/folder-viewer/src/waveform.rs`: `04520929841861e11deb2f795bea9f943857454076d318a61bfcb522ab23243c`.
