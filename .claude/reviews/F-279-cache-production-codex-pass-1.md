# F-279 cache production slice independent review, pass1

Verdict: 0 defects, 0 smells, 0 nitpicks in the bounded source slice. The constructor and caller migrations are suitable for the coordinator's serialized compilation, tests and semantic mutation controls. No execution or whole-feature acceptance is inferred.

## Exact input

Reviewed immutable full tree `12d4284479b7baf6d14a75c5c8e7fc67caf3fc81` against root-reviewed fixture baseline `0fca70fb33852611e13d5cc45bf1d625c7941e4a`. Complete ten-path delta inspected, together with relevant actual caller/error/placement consumers and approved F-279 AC4/AC5/N5. Independently confirmed the reviewed shape fixture is byte-identical. Original constructor-site census is12 excluding that fixture, and final census is13 because the malformed image_cache row now directly tests its refusal rather than going through the valid-frame helper. No old constructor call was left infallible. Receipt: `/private/tmp/F279-cache-production-independent-accounting.json`.

## Constructor and refusal ownership

DecodedFrame::new itself now returns the approved Result, with public ShapeError and ShapeRejection exported from the crate root. No parallel unchecked constructor remains. The actual checks run description.sample_count first, then checked container multiplication, then exact byte length, then exact ImageDimensions equality. Error payloads retain correct expected/actual direction. An odd-column subsampled description wins before either length or plane disagreement, while length wins before plane mismatch.

StoredBits permits only8/16/32 containers, so division by8 is exact and usize::from is a widening conversion. Both sample count and byte product overflow refuse as Description(LengthOverflow), matching the reviewed32/64-bit fixture reasoning. No unchecked size multiplication, unsafe code or new render-loop allocation is introduced.

Every rejection returns the original samples variable by move in a concrete struct, with no clone, truncation, mutation, replacement allocation or discarded vector. This holds independently for sample-count refusal, byte-product overflow, length and plane cases. Success also moves the same original vector into the frame. Budgeted::bytes remains its actual length. Description and plane remain the caller-supplied values on success, preserving exact source lookup semantics.

## Caller and test migration review

The example-server tilt route still constructs3x4 unsigned16-bit frames with exactly24 bytes and matching plane dimensions. Its Option-returning fixture helper maps a shape refusal to its existing fixture-error path with .ok(), preserving the public500 fixture response rather than panicking. Geometry validation and tilted/orthogonal comparisons are unchanged.

The oracle's moved-spacing reconstruction preserves the existing description and plane grid and maps refusal to volume-frame-refused. Its decoded-slice construction maps refusal to frame-shape-refused. Both preserve their existing Result channels and named distinction. A new refusal during real corpus production remains a finding, not a declared unsupported case or passed row. No oracle acquisition was run here.

All test construction helpers now return a local concrete combined error with From conversions and manual Debug that reads the actual payloads. Valid-frame errors still fail their tests through the existing Result path. No unwrap/expect or infallible wrapper hides constructor refusal.

The three plan-named malformed test dispositions retain their purposes:

- The valid524,288-byte budget row stays unchanged, while its invalid100-byte counterpart now directly asserts Length524288/100 and the returned length, before cache admission.
- The over-budget insert uses a valid10x13x2=260-byte frame against250 instead of malformed251 bytes. Its expected Refused event and non-eviction semantics remain a budget test, distinct from shape rejection.
- The formerly short decoded slice cannot now be constructed. The replacement uses two valid2x2x1=4-byte frames, constructs the volume and exercises public place with3 bytes, preserving the exact SliceSizeMismatch4/3 error. Actual place checks length before write. Other construction sorting/geometry tests remain unchanged. No private malformed-frame back door was added.

Additional migrated fixtures are necessary and retain their independent invariants. The event-accounting proptest still generates byte counts1..299, keys and operation sequences, and keeps the event-only shadow map plus both conservation equalities. Its dimensions now agree with bytes using mono rows=bytes,columns1. Dimensions are not an input to that event-accounting oracle, and both budget-admitted and budget-refused cases remain. The release-series test still admits the same192 bytes, releases the same five32-byte values and exercises the same161-byte replacement/eviction arithmetic, with only agreeing mono grids. Scroll fixtures and their FrameSource helpers both move to1x3 grids for the same three sample bytes. Their missed-neighbor, exact own-sample and stale-encoded-source assertions remain literal and unchanged.

The other volume assembly, construct, levels and tilted changes propagate the fallible signature without changing spacing, orientation, sorting, placement, supported voxel-kind or mip-level expectations. Existing mismatched spacing/dimensions tests use individually valid frames and therefore still reach their intended volume refusal. RGB multi-sample volume-refusal fixtures remain individually valid3x4x3=36-byte8-bit frames, so the new constructor does not preempt the intended unsupported-volume-layout check.

No policy/tolerance, oracle classification, source identity, expected pixel value or gate is weakened. The immutable shape fixture still contains the independent exact length, grid, check-order and all-class original-allocation controls.

## Required execution and scope

This source verdict does not assert AC4/AC5 passed. Native compilation, all-target lint, cache/volume/viewport/example-server tests, named oracle caller compilation and the approved length/ordering/ownership mutation controls are coordinator-owned and were unexecuted at handoff. A compilation failure now counts as an implementation issue, not the earlier intentional missing-API scaffold state. Restored green must bind the actual final tree. Target32 behavior and real oracle outputs must not be inferred from host source reasoning alone.

The rest of F-279 remains outside this slice: committed-session shape admission, ICC lookup/depth work, colour-region behavior, browser controls, documentation integration and feature acceptance. No whole-feature approval follows.

No Cargo, rustc build, browser, security/CSP check, guard, probe, encoding, memory or performance acquisition was executed by this reviewer. Own work was immutable source/diff and read-only census/hash comparison. No tracked file, index, canonical record or artifact was edited.
