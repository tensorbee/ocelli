# F-241 folder source and planes transport design review, pass2

Reviewed canonical plan SHA-256 aaa8b26972fe999474c40edeb7a32cc51cdfec9a0b21747d281f68abd144c76e, final Folder source and planes transport section, against pass1 and actual accepted327f source. Read-only source/design review, no execution or edits to product, plan, index or tracked reports.

Disposition: **1 remaining defect, 0 smells, 0 nitpicks**. All three pass1 findings are closed. The remaining timeout-release race requires an explicit page-owned qualification rule before this complete route grant.

## D1. A late timeout must not mint a newer release over an already newer want

The draft now gives each upload a bounded owned15-second settlement race, and says a timeout clears its native wanted tuple through a higher-issue release before another operation uses the slot. The page owns the one increasing issue counter, but the text does not specify who mints this release or how the old timeout is qualified against a newer slot choice.

Counterexample: slot0 upload issue41 is outstanding. The page issues and accepts want42 for a new sample or replacement worker. An already queued timeout notification for41 arrives late. If its handler simply obtains the next issue43 and sends release, it revokes current42. A worker-owned issue increment is worse because it cannot order all page/worker replacements. The promise race and WAITS/source checks prevent old worker adoption, but do not by themselves prevent the page from issuing a fresh native release with stale intent.

State the exact rule: the worker reports a scalar timeout qualified by file/page/slot/issue/epoch, never mints a page issue. The page compares that complete tuple to its CURRENT slot tuple. Only if still identical may it increment the page-owned counter and send higher-issue release, gating further slot use until that release or a successful newer want/release. If a newer tuple already exists, ignore old timeout for native mutation. If the release fails, preserve the unusable state for the matching current tuple only. A later release response must not mark a newer tuple unusable or clear it.

Add a controlled race with timeout41 notification delayed until want42 succeeds, then deliver both the timeout and its late HTTP result. Current42 remains usable, no release43 is sent for41, and no worker/public adoption occurs. Keep a positive timeout-current41 case proving the page really sends a higher release and handles its failure. This combines the new transport deadline with the slot high-water authority rather than testing them separately.

## Pass1 D1 closed: feasible metadata-only serialization

The plan no longer depends on the incompatible strip walker. It captures preparation declarations, consumes ParsedDicom::into_object, removes all three top-level pixel payload tags and serializes that same object through bounded fallible writing. ParsedDicom::into_object is the existing concrete method at ocelli-dicom/src/parse.rs:168. dicom-object0.10.1 InMemDicomObject::remove_element at mem.rs:1129 removes the owned element and resets length, rather than retaining its fragment value.

I inspected the locally installed primary crate source at /Users/atulsharma/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/dicom-object-0.10.1/src/lib.rs. write_all at998 writes preamble, magic and File Meta then calls write_dataset_impl. The latter resolves the recorded transfer syntax and at1079 accepts Codec::None or Codec::EncapsulatedPixelData directly through DataSetWriter, without requiring a pixel decoder. The registered video transfer syntax descriptors are present in dicom-transfer-syntax-registry0.10.1. This makes the selected metadata serialization route feasible while preserving the video UID. Runtime synthetic source preparation/metadata reread remains an implementation control, not established by this static audit.

The metadata writer must still enforce its cap over every Write call, including final buffered flush, and return the allocation/limit failure. No clone of ParsedDicom or retained Pixel Data fragment owner follows from this design. FV1 now explicitly requires real H264/HEVC metadata serialization and subsequent facts access. The old uncompressed image stripping behavior remains outside this provider change.

## Pass1 D2 closed: concrete per-slot producer ownership

The draft now gives each occupied video slot one lazy private Folder worker and wasm instance, at most nine per page. Each has independent VIDEO, WAITS and OPEN_INTENT, so two native slots correspond to two actual decoder/target lifetimes. Hide/removal, source replacement, slot release and page unload retire the appropriate worker only. FV13 covers actual independent workers and replacement of one without disturbing the other.

The private open binds immutable destination and upload callback. The private show captures the reserved issue together with actual worker epoch/target/generation before awaits, preventing an older copied frame from being labeled with mutable current issue. Native cache hit skips the show. A miss does not inherit the library Session-held predicate or decoder-history fast path. Existing library signatures remain unchanged.

## Pass1 D3 closed: separate upload settlement bound

The owned AbortController,15-second promise race, once-only settlement, timer/callback cleanup and ignored-abort late-result treatment are now explicit. The plan correctly distinguishes this from decoder backstop and acknowledges browser transport ownership of a request body until an ignored fetch ends. It does not claim abort immediately frees that body. FV14 is a direct functional control, with no latency or throughput score.

Only the native revocation ownership/qualification race above remains open. Newer source/target/generation checks must also be applied before translating the timeout into a scalar response, as the draft already requires for late outcomes.

## Fixed-header and copy composition

The route now names canonical decimal headers for issue/sample/slot/epoch, refuses duplicates and requires those scalars to match the binary fields. This makes exact admission qualification possible before payload-sized allocation. Small existing bounded header read-ahead is explicitly distinct from collecting a whole body. Fixed header arithmetic remains48 bytes and exact tight payload formulas remain coherent.

Folder allocates prefix+allocationSize once, exposes only the payload view to copyTo, closes VideoFrame before filling header/fetch, and records offset/length so no prefix becomes a plane. Library retains offset0 behavior. FV15 rejects a second full-plane concatenation or mutable-issue labeling. The upload body is a worker-owned ArrayBuffer, never a wasm view across await and never a pixel-bearing message to the main thread.

## Adjacent native transaction challenge retained

Prepare A outside the lock, then evict or forget its original PostedBytes before install: the exact live owner check must reject. Hold upload conversion A/slot0/41, accept slot1/9 independently, then replace slot0 with42:41 must refuse without changing slot1. If reserve_for_insert evicts A itself, even42 cannot acknowledge200. Both source and frame admission are required, and a response-local rejected frame Arc is not success. The revised draft retains those requirements, so these remain implementation tests rather than new design defects.

## Limits

No tests, builds, mutation, browser, GPU, network, security suite, benchmark, timing, RSS or HWM observation was performed. No product, plan or index edit was made. Source feasibility, bounded design readiness and executed native/browser acceptance remain separate claims. No full-feature or sprint approval follows from this review.

## Coordinator ruling

Only the page owns issue increments. It must compare the complete timeout
tuple to its current slot before issuing release. Old timeout41 after want42
sends no release43. Release completion/failure is qualified independently.
FV16 now requires both the old-timeout race and a positive current-timeout
release/failure control. Final independent closure remains required.
