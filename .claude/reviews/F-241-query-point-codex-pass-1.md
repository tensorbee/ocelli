# F-241 C2a borrowed point kernel review, pass 1

Disposition: 0 defects, 0 smells, 0 nitpicks after the coordinator's explicit test-count correction. Bounded component source is ready. Actual Session and native video lifecycle integration remain unproved.

Reviewed immutable tree `2b0b586ce815defa3f1ce464213ce6bce01a00f9` against accepted C1 `216a92d4252b8ae8782d13372a2ebfbee2687d19` in `/private/tmp/ocelli-s48-f241-query-glm`. Exact delta is query.rs's eight-line child-module declaration and new video/query_engine.rs. I independently hashed the immutable blobs: query.rs `bf24f28ac03ff9dde9ff6a432a1048419dc19bbbe71f594591837db613ae2528`, query_engine.rs `bfc0cf8004c02d3cf12447fb5680a901ef650534fb282ee4436be2fda317d5a9`. Parent video.rs, Cargo and plan remain outside this delta. The supplied unchanged approved plan hash is `29108ba79433f3778cab6aba4363aa68961d6a40e89d08fb843d69d674d8e83d`.

## Source result

The point evaluator borrows both the parsed QueryRecord and a concrete PointQueryContext containing an immutable slice of actual ocelli_core::Stored triples. It has no heap allocation, mutation, decoder, cache, window/invert operation or frame copy. RegionUnsupported is an explicit internal outcome before point-specific lifecycle checks, not an implementation of ROI or an externally serialized refusal code.

For a point, precedence is released, absent/different active epoch, absent/different committed frame, exact checked sample shape, then grid and selected RGB finiteness. Epoch comparisons are equality only. The revision and request id come directly from the parsed u64 values with no new counter or narrowing. Result column/row and identity fields are echoed.

Checked width*height*3 and exact slice length reject short, long and overflowed shapes. After column<width and row<height, pixel=column+row*width is at most width*height-1. Therefore base=pixel*3 and base+3 fit the admitted exact sample extent. Direct arithmetic following these established bounds cannot overflow on the supported native or wasm32 domains. Bounds-checked get extracts exactly three entries, and all three must be finite. No other pixel is inspected. Raw negative and above-255 f32 values are copied unchanged into the scalar triple.

A zero dimension with nonempty samples is SampleShape21, as the fixtures assert. With an empty slice, exact product zero instead passes shape validation and the coordinate is InvalidPoint22 at the grid check. This follows the supplied exact-product-then-grid ordering. The tests do not establish a stronger claim that every zero-dimensional context is code21. A real Session adapter must establish a valid committed frame before constructing this context.

## Independent arithmetic and adjacent combination

For the 3x2 fixture, (1,0) is pixel1 and samples3..6: [20,40,-3.5]. (2,1) is pixel5 and samples15..18: [60,120,18]. Origin is [10,20,300]. These distinguish row-major width stride, RGB interleave and clipping. Selected nonfinite components each refuse the entire point, whereas NaN at origin does not contaminate the final finite pixel.

I additionally traced a context with an opaque epoch at u32::MAX, matching committed frame, and a requested pixel containing [-0.0,300,-3.5] while another pixel contains infinity. Matching epoch is accepted without epoch arithmetic, only the selected triple is checked, and the returned raw f32 fields preserve negative-zero and out-of-display-range values. Changing committed frame while leaving the same buffer and active epoch returns FrameUnavailable before consulting even an invalid coordinate or its samples. This discriminates supplied-context lifecycle precedence from selecting bytes based solely on the remaining buffer. It is static source reasoning, not an actual Session or physical-canvas lifecycle execution.

## Tests, mutation and receipts

I independently count 15 new #[test] entries in query_engine.rs. Root's named inventory records 160 to 175, exactly 15 added and none removed. The author receipt's original 12 claim has been explicitly revoked in its appended Coordinator test-membership correction. No source rerun is required for that prose correction.

The tests traverse the actual C1 packet parser, not a fabricated QueryRecord, then invoke the concrete evaluator. Setup failure propagates an error. Numeric comparisons in the frozen source compare f32 bit patterns, with no tolerance introduced.

The retained author mutant log has five actual runtime assertion/wrong-result failures: origin and (1,0) read the next row, and final-row queries become InvalidPoint. It demonstrates that shifting the address to (row+1)*width changes intended numeric outcomes, rather than failing compilation or setup. However, the log's assert_eq RGB statements and panicking setup belong to an earlier test draft, while the frozen final tests use bit comparisons and Result errors. Accordingly this is historical sensitivity evidence for the same address error, not a claim that the exact final test bytes were mutation-executed. The frozen source has restored row_index*width, and root's unique final-tree receipts independently establish green checks.

Root's `/private/tmp/S48-F241-root-query-point-2b0b586c/results.json` records eight direct exits zero with before/after hashes unchanged: native video feature tests, default native tests, strict native video clippy, fmt and four scoped guards. Root retains unique tree-qualified guard proof and a snapshot instead of treating reused generic temporary filenames as another component's evidence. These are parent executions, not mine.

## Scope limits

This review was immutable source/diff, hash, test-source and receipt/log inspection only. I ran no tests, builds, browser, GPU or measurements and changed no product/index files. All query code remains cfg(test)-declared. The borrowed context's fields are caller assertions. There is no actual Session/VIDEO epoch and committed-frame adapter, released-state integration, owned bulk ticket, query scratch admission, ROI, readback codec, exported WASM ABI, worker/public API, physical bitmap or browser proof here. The checked CPU component does not establish those future integration guarantees.

## Coordinator final-source negative and disposition

Root accepts this bounded CPU component at2b0b586c. Root separately executed the exact frozen final point_1_0 test in an isolated complete-provider review checkout. Changing only row_index to row_index+1 in the row stride produced own exit101 and the intended exact RGB-bit mismatch. Restoring the original engine bytes produced own exit0 for the same selected test. Source SHA and staged tree match the frozen candidate after restoration. No authored checkout was mutated.

Evidence: /private/tmp/S48-F241-root-point-final-negative-2b0b586c/results.json and its raw mutant/restored logs. The initial root classifier expected an assertion panic, whereas the final test returns a named Result error. Root corrected that classification against the existing raw logs and retained the initial classifier result. Native execution was101 then0 throughout. This final-source control closes the historical-test-draft limitation above.

The15-added/zero-removed named inventory is /private/tmp/S48-F241-point-test-membership-2b0b586c.json. All eight scoped root checks pass with stable source. These observations establish the borrowed point kernel only. ROI, scratch capacity, binary readback, actual Session and VIDEO validation, exported module, public worker and browser consumers remain open. No feature ledger, canonical product integration, commit or push occurred.
