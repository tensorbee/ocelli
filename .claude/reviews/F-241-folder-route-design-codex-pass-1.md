# F-241 folder source and planes transport design review, pass1

Reviewed canonical plan SHA-256 a12c39585baf64f59c706942c050a7369b976f874e2c24b97f812653cf8076c2, final section Folder source and planes transport proposal, 2026-11-17. Source audit used accepted provider virtual tree327f2d925979ba8f5b2c841bc6c39dc8c495bf7c and the earlier private groundwork. Read-only design/source reasoning, no execution or product/index/plan edits.

Disposition: **3 defects, 0 smells, 0 nitpicks**. The native ownership and fixed-header approach is coherent, but the metadata provider rejects all video inputs and two worker lifecycle contracts need concrete resolution before implementation grants. This does not reopen approved FH1-FH11.

## D1. Existing split_pixel_payload cannot produce metadata for any video syntax

The source owner requires bounded metadata-only bytes through existing split_pixel_payload and refuses preparation when stripping is unsupported. Actual preview.rs:2989 split_pixel_payload calls dataset_origin, which accepts only the three uncompressed UIDs1.2,1.2.1,1.2.2. Every registered video syntax returns None. Even admitting those UIDs is insufficient: pixel_value_span rejects undefined-length Pixel Data, while the video route requires encapsulated undefined-length Pixel Data. The literal design therefore refuses all valid video sources before installation.

Specify an actual supported metadata-only provider from the parsed object, or explicitly extend the walker for the registered video encodings and encapsulated item sequence. Preserve non-pixel metadata, retain no hidden full Pixel Data owner and do not reparse the original body after claiming release. Name the provider in the write set. Add a real synthetic H264/HEVC preparation and subsequent per-sample metadata success, plus malformed/refused preparation controls. Existing native image stripping is not this proof.

## D2. Nine native slots have no matching worker ownership contract

Native PageToken/slot/issue correctly supports independent viewports. Actual Rust glue has one VIDEO, WAITS and OPEN_INTENT set per wasm instance, one accepted VideoSession and one target/generation. A single page worker/instance serving two slots cannot maintain independent concurrent shows: the second show retires the first and a second source open replaces it. The draft does not name the concrete instance multiplicity or retirement ownership.

Choose a bounded ownership shape before the worker/page handoff. One lazy Folder worker and wasm instance per occupied video slot, at most nine, is straightforward and reuses the same producer implementation. Name release/close/termination on hide, viewport removal, source replacement and page unload. Alternatively specify how a multiplexed/serialized producer settles independent slots without unwanted source/target replacement. Add a two-slot actual worker/page control, not only native reservation tests.

## D3. Existing decode backstop does not bound asynchronous HTTP upload

The draft says timeout remains the same provider while Folder adds an HTTP await between copy and WAITS settlement. Actual on_output marks WAITS.receive before spawning copy. In backstop, received output leads to BackstopDecision::Return, then show_until awaits the settled Promise. A hanging upload is therefore outside the existing decode deadline and can retain its promise, closed-frame planes and source lease until an unrelated release/replacement. Server socket read/write timeouts are not a defined worker fetch settlement contract.

Specify an owned upload deadline or explicit transport lifetime bound, its named refusal and once-only WAITS settlement. Clear its timer and owned AbortController on completion/supersession/release. Race settlement even if abort is ignored, requalify source/target/generation after response, and ensure late200 cannot adopt worker/public state or restore an older native issue. Caller signals remain separate. A controlled held-response test can establish cancellation/late-continuation behavior without performance acquisition. Do not claim the existing decoder backstop supplies this.

## Confirmed admission and fixed-header arithmetic

Header length is correctly48 bytes: two u32 prefix fields, one u64 issue and eight further u32 fields. Explicit LE encoding, reserved0, exact Content-Length/header/payload agreement and tight formats are coherent. I420/NV12 need3*pixels/2 bytes and I420P10 needs3*pixels for positive even extents. The maximum48+3*floor(64MiB/12) is conservative for all formats without enlarging the library pixel ceiling. Source dimensions/depth and foundation width remain additional authorities.

The fixed header must be read and exact issue/sample/workerEpoch qualified before payload reservation. Merely validating FileId/page/slot HTTP headers cannot establish the tuple whose remaining fields have not yet arrived. The draft requires a new route-specific read phase before the current generic full Request body collection.

Prepared source ownership under the existing File key and exact original PostedBytes owner comparison is appropriate. A surviving Arc or Flight is explicitly insufficient. The final post-conversion source/tuple check under the cache lock, rechecking source after reserve_for_insert, addresses the current store_frame_with resurrection gap. Requiring BOTH live source and admitted frame before200 correctly rejects a response-local reader as success evidence. If reservation evicts the source itself, acknowledge no frame. Ordinary converted hits can remain usable after source eviction, while another miss needs a newly posted identity.

Source lease overcount is conservative and distinct from RSS. Implementation still must establish actual stream/table/TS-reassembly/metadata capacities, body, words and RGB lifetimes. During preparation the borrowed original PostedBytes must also retain its actual-capacity inflight charge through replacement, even though it is not yet a prepared-source Arc. Conversion permits bound simultaneous RGB allocation, not arbitrary original-body parsing or source delivery by implication.

## Independent lifecycle challenge

SourceA/FileIda, slot0 issue41 frame5 has a complete body and held conversion. Slot1 issue9 frame8 of the same source proceeds. Slot0 requests issue42 frame7. Old conversion41 must refuse stale without inserting frame5 or changing slot1. If reserving frame7 evicts A itself, even current42 must refuse admission rather than200. After forgetA/openB with a coincident worker epoch, old a/41 must still refuse. The proposed native authority handles these cases if implemented atomically. FV2/FV4/FV5 should exercise the combined transitions, not isolated stale booleans.

At the shared producer seam, capture issue together with the actual requested target and source/generation BEFORE copy/upload awaits. Reading a mutable latest issue when an older copy completes could label old pixels as a newly authorized request. Name the Folder destination installation and show entry, make destination immutable for its accepted open, and let a native cache hit skip show while a miss bypasses library Session-held fast paths. These are concrete consequences of the selected producer contract, not permission to implement another decoder.

The48-byte header plus owned planes need an explicit bounded buffer assembly. The clean option is allocating prefix+allocationSize once for Folder and giving copyTo a view after the prefix, preserving the Library buffer convention. If implementation instead concatenates another full payload, that second owner must be declared and charged. Do not hide it behind the phrase owned buffer. A control should distinguish prefix offset from source-plane offsets and preserve the existing close-on-throw/rejection behavior.

## Scope

No product, canonical documentation or index was changed. No tests, build, browser, GPU, network, security suite, benchmark, timing, RSS or HWM work was run. This is design readiness, not executed native upload, worker playback, physical presentation, resident-memory, whole-feature or sprint acceptance. Root has supplied intended rulings for a next revision. Those rulings are not credited as changes to this frozen reviewed draft.

## Coordinator rulings

D1 replaces the uncompressed walker with bounded serialization after consuming
the actual parsed object and removing pixel elements. D2 assigns one lazy
worker/instance per occupied slot. D3 adds a separate owned15-second upload
settlement race and native issue release. Revised draft also names duplicate
HTTP/binary correlation fields and an offset48 copy destination so no second
full plane allocation is required. Independent closure remains required.
