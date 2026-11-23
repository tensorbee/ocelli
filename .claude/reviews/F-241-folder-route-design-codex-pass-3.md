# F-241 folder source and planes transport design review, pass3

Reviewed canonical plan SHA-256 30190a44c8bc6645f1cebecb07f1578d52e20789ab0f3f3ef92eb179495b997c, final Folder source and planes transport proposal section, against pass2 and the accepted327f source audit. Read-only closure and adjacent lifecycle reasoning, no execution or edits to product, plan, index or tracked reports.

Disposition: **0 defects, 0 smells, 0 nitpicks**. The bounded route contract is ready for its separate implementation handoffs. This is design approval only, not source implementation, HTTP/browser acceptance, measurement or F-241 completion.

## Last finding closed

Worker timeout reports now carry qualified scalar file/page/slot/issue/epoch identity and never mint a page issue. The page compares against its current complete slot tuple before advancing its own counter. A stale timeout from41 arriving after want42 has no native mutation. An identical current timeout can create a higher release and gate further use until that release or a successful newer operation.

Release success/failure is itself qualified. A failed release affects only its still-matching tuple, and a late release response cannot clear or mark a newer tuple unusable. Abort alone never counts as native revocation. FV16 requires both the delayed-old-timeout control and a positive current-timeout release, including failure handling. This closes pass2 D1 without relying on worker epoch as a substitute for source or issue identity.

## Adjacent ordering challenge

Current41 times out and page issues release42. Before its HTTP result arrives, the page issues want43 for another sample or replacement worker. If native processes43 first, late release42 is stale and cannot revoke43 under the existing high-water rule. If native processes42 first,43 supersedes it normally. Either response ordering leaves43 authoritative. The page's release callback must compare its captured tuple/operation identity before changing usability, as now stated.

A second old41 timeout notification cannot create release44 after43 because its complete tuple no longer matches. A coincident epoch in a replacement worker or a different FileId still does not match. Independent slot1 remains unaffected. These are consequences of the approved per-slot high-water and callback qualification, not a new source of counters or an extra retirement map.

## Previous closures retained

The metadata-only owner consumes the actual parsed object after authoritative preparation, removes top-level integer/float/double-float Pixel Data and writes through bounded fallible serialization. The incompatible old split_pixel_payload walker is explicitly excluded. The local dicom-object0.10.1 write_all and EncapsulatedPixelData dataset writer path was inspected in pass2 and remains a feasible provider without a pixel decoder. Its actual synthetic preparation/metadata-read evidence remains required by FV1.

Each occupied slot owns one lazy Folder worker and wasm instance, bounded by nine, with independent existing VIDEO/WAITS/OPEN_INTENT. The shared producer implementation remains single-owner. Immutable per-open destination, show-time captured issue/epoch/target/generation, native-hit bypass and required-upload miss prevent one slot or decoder history from answering another's request.

The separate15-second owned upload settlement race, AbortController cleanup, once-only outcome and late-result suppression remain explicit. Browser ownership of an ignored request body is acknowledged, not claimed freed on abort. FV14/FV16 establish functional lifecycle behavior rather than performance scores.

The48-byte fixed header, canonical matching HTTP scalar fields, exact tight planes and route-specific header-before-payload admission remain coherent. Folder's single prefixed allocation and payload view preserve close-before-fetch and avoid a second plane owner. Library copy/landing stays offset0. FV15 requires this actual composition.

Native source replacement and upload still require exact live owner checks. Post-conversion tuple validation, source recheck after cache reservation and BOTH source/frame admission before200 protect stale work and source self-eviction. Surviving Arc and Flight alone authorize nothing. Converted source completeness does not retire encoded seek authority, while ordinary LRU/forget can revoke it. Capacity and temporary-reader accounting remain separately testable owner claims.

## Limits

No tests, builds, mutation, network, browser, GPU, security suite, benchmark, timing, RSS or HWM observation was performed. No code or canonical documentation was changed by this reviewer. Implementation, final native HTTP, matched actual Chrome playback, module closure, query/library regressions and deferred performance observations remain required. No whole-feature or sprint approval follows from this design review.
