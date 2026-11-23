# F-202 identity and lifetime repair independent review, pass1

Bounded repair-delta verdict: 0 new defects, 0 smells, 0 nitpicks. One separate native-route source defect is confirmed below: canonical little-endian decoder output is unpacked using the original big-endian transfer order. The full candidate remains unapproved. D4 encoded identity is only partially repaired, D3 per-step allocation remains open and actual wasm pointer/caller proof remains pending.

## Exact input

Reviewed immutable full tree `c669a7026a615af2f53400e872dd8e8833e319b1` against independently reviewed `93d493cbba5e6a436fca4831fdf4a9e7f6393ccf`. Exactly remote.rs and tests/remote_independent.rs change. Read complete delta, surrounding stage/decode/facts callers, ContentId composition and the native decoder's output contract. The live worktree is not an input to this verdict.

## Encapsulated identity repair and independent fixture

The compressed decode branch returns ContentId over the actually concatenated requested frame fragments, with the proven staged instance UID and actual transfer syntax UID. It hashes the encoded prefix of length written, not unused scratch capacity or the decoded raster. The hash is returned only after successful decoding and then written to the existing facts field. No expected input identity is invented from requested pixels. This repairs the equal-decoded-pixels compressed identity alias covered by the new RLE fixture.

The fixture creates a64-byte single-segment RLE header with segment count1 and first segment offset64. PackBits control255 is signed-1 and repeats the next byte twice. Two control0/value10 literal runs also decode to two10 samples. Both encoded frame values have even lengths66 and68 and need no inserted payload pad. They retain the same instance UID and RLE transfer syntax while differing in encoded data. The fixture validates both actual decoder outputs as10,10 before invoking the route and asserts literal f32 sample bytes for10,10. Expected facts content identifiers are literal constants, not generated through ContentId in the test.

Independently recomputed the approved length-prefixed FNV1a64 composition using exact integer byte folding, little-endian u64 lengths, offset14695981039346656037 and prime1099511628211. Results are16739795816260031616 for66 bytes and13893028285804994119 for68 bytes. Both match the fixture and author receipt. Own arithmetic receipt `/private/tmp/F202-reviewer-independent-rle-FNV.json`, own0. This calculation imports no product hash or decoder.

Inspected actual pre-fix compiled semantic RED: tree2001022bd52ddd2309987023084fcef6bad686c1, own101, both route identifiers were6963510420537653324 despite the distinct encodings. This is the named equal-decoded-content failure, not a compile/setup error. Final coordinator receipts at exactc669 record3 native tests and decode-only all-target clippy own0. Those are separately executed coordinator observations.

The native branch still hashes canonical decoded frame bytes. Therefore this report explicitly does not close D4 for all transfer syntaxes. Native/big-endian identity and actual encoded-input coverage require the planned additional controls and source repair.

## Facts allocation and monochrome scratch

The facts record now owns a `Box<[u8;76]>`. The address is obtained from its heap slice before moving Staged into the route. Moving Staged, its option or the containing route moves the owning box handle without relocating the76-byte allocation. Existing write_facts dereferences that same box and does not replace it. release_body still drops the staged owner and removes the exported address. This repairs the specific inline-array address invalidation in source.

Native address diagnostics are synthetic addresses on the host, so native pointer equality alone does not establish a real wasm32 pointer/copy-out contract. The actual generated wasm export/public caller proof remains pending. No global lifetime guarantee or feature acceptance follows merely from Box ownership.

rgb_scratch now allocates only for SampleKind::Colour. Monochrome gets an empty Vec. The monochrome decode arm does not access that scratch. The colour branch retains its original size and uses it for actual transformed RGB. This removes the identified unused full RGB scratch for mono in source, without changing samples or suggesting a measured memory improvement.

The six production lint repairs remove redundant/fallible conversions, use a checked fragment prefix and simplify checked-multiply inspection without changing error ordering, range or copied bytes. Root fixture lint repairs retain the independently specified expected quantities and bounded indexing diagnostics. The multipart helper extraction keeps transport semantics unchanged. No lint configuration or allowance changes.

## Separate open defect: canonical native output is unpacked with wire byte order

The actual NativeFrameIndex::decode_frame contract states that it extracts packed canonical little-endian output. The remote decode path correctly reconstructs source OW words in the source transfer syntax's order for that index. After extraction, however, decode_staged passes staged.frame_bytes into StoredPixelDescription::unpack with staged.byte_order, which is still selected from the original transfer syntax.

For accepted explicit-big-endian16-bit input containing word0x0102, native reconstruction/input indexing yields canonical bytes02,01. Reading those canonical bytes as BigEndian gives0x0201=513 instead of0x0102=258. Nontrivial32-bit values are likewise affected. Symmetric-byte or8-bit fixtures cannot detect this. The code therefore risks wrong modality/display values independently of the separate content-identity question.

Use the decoder's declared canonical output byte order when unpacking its output. Keep original transfer order only where reconstructing/hashing the encoded native input requires it. Add an independently literal non-symmetric big-endian16/32-bit control, proving original transport order, canonical frame output and final modality bytes separately. This is a source-confirmed existing candidate defect, not introduced by the c669 delta. Root had independently noted it. Actual native semantic RED/GREEN is pending and not claimed here.

## Remaining boundary

D3's per-step allocations are unchanged and remain open, including native word materialization and encoded-frame indexing paths. Existing source comments asserting no per-frame allocation are not qualified by this partial repair. Encapsulated identity evidence does not close native identity. Source-stable boxed storage does not replace actual wasm/public caller acceptance.

No Cargo, rustc build, browser, guard, security/CSP check, probe, encoding, timing, memory or performance acquisition was executed by this reviewer. Own execution was only independent integer arithmetic. No tracked file, index, canonical record or artifact was edited. This report approves the bounded fixes for continued development while keeping the candidate's separate source defects and required acceptance open.
