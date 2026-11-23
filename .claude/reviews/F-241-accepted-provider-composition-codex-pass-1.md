# F-241 accepted-provider virtual composition review

Reviewed final virtual tree `327f2d925979ba8f5b2c841bc6c39dc8c495bf7c` and its three recorded accepted-source merge steps. Read-only Git object, source, AST/literal and hash inspection. No product/index/checkout changes, builds, tests, GPU/browser, runtime or measurements by this reviewer.

**0 defects, 0 smells, 0 nitpicks** within this literal accepted-code composition. This is not canonical integration, new artifact/runtime acceptance, whole-feature or sprint approval.

## Whole-tree accounting

Independently compared mode/type/blob entries for every path across each base/ours/theirs/result tuple, including deletions. Step1 has exactly the four recorded overlapping paths: Cargo.toml, video.rs, video_glue.rs and decode_graph_check.py. Every nonconflicting path equals its expected three-way result. Steps2 and3 have no differing overlapping path and every result path equals its expected three-way result. All three result trees contain2659 paths. No unaccounted addition, removal or lost accepted file was found.

The steps are:

1. Base1f00779e, ours accepted E6e6d715d9, theirs accepted C3baa93e3e, resultad0524e8.
2. Basebad6dff7, oursad0524e8, theirs accepted C4bc195030b, resultb92148b7.
3. Baseada7a7d5, oursb92148b7, theirs accepted LW9S112c041d5, final327f2d92.

## Four overlapping resolutions

Cargo preserves E6 optional serde/serde_json dependencies and their video feature activations while promoting C3 optional geom and removing only the obsolete dev geom edge. Parsed manifest feature membership is the exact set union of both accepted parents. No duplicated dependency key or new version appears. Cargo.lock remains the accepted E6 entry under the independent whole-tree comparison.

video.rs retains the actual E6 dicomweb_input module, OwnedInput::Dicomweb, prepare_owned arm, owned_input_of_kind validation and existing accepted kind2 tests. C3 retains promoted query module, typed refusal21-24, VideoQuerySource, Session qualification adapter and tests. Source-body comparison found exactly one each of prepare_owned, owned_input_of_kind, claim_owned_bytes, video_query_readback and video_query_committed, each byte-identical to its respective accepted parent. No duplicate actual implementation or alternative routing body appears.

video_glue retains the E6 claim_owned, video_open_input and open_claimed bodies byte-identically. The open entry still calls claim_owned once before kind validation/native preparation, preserving supersession of an older pending candidate by an owned invalid newer input. C3's private synchronous query wrapper and exported query function are both byte-identical to C3. The two functions named video_query are the intended private adapter and namespaced export, not duplicate same-scope bodies. Query still uses Session take_bulk and VIDEO try-borrow, never claim_owned, and never stamps OPEN_INTENT. Import reconciliation includes E6 owned_input_of_kind without discarding the C3 query route.

The checker retains E6 serde/serde_json exact feature requirements plus C3's named dep:ocelli-geom. Parsed VIDEO_ALLOWED is exactly the accepted parent set union. No dynamically expanded parser graph, blanket exemption or extra allowed package is introduced. Other feature restrictions remain intact. Comment/line arrangement of the dicom/geom pin adds no semantic change.

## Final component identities

Independently verified exact blob equality:

- query.rs and query_engine.rs equal accepted C3baa93.
- core video.worker.ts and video-protocol.ts equal accepted E6e6d715d9.
- core video.ts equals accepted C4bc195030b.
- browser video.mjs equals accepted LW9S112c041d5.

Final SHA256 values:

- Cargo.toml: `f021b617829710969c4f48a7c11c3b5e6c23e67dee6ba1cd857de8c4ccce5f90`.
- video.rs: `24b368463508436c3809ad08e6eb0febf34afc76448cf0a5833ab6068eb0f0db`.
- video_glue.rs: `bd62fc789974cd4125cac62d17abf9bd74c5581397d3b004a8b96cfe9d637a22`.
- decode_graph_check.py: `e03850ef6171bcb81f4c77224467807b031c64bcb49f60c5888a6c6340d2ba9a`.
- video.ts: `4adc709c6b0558f4aa72fe0828c44f0271e5374398a29db082f12afac01a76fa`.
- browser video.mjs: `6104138cacdcd8ea151f90594d53d0a42fba5ce44cc145d7eaef6ac612200669`.

The composition record reports canonical indexd0a1be8ce80a64a601e304d628757f8413878b25 unchanged during preparation. This review did not manipulate or re-record the canonical index. Whole-feature integration base remainsbcb40b67de72f7682c7499105e0a81e369389726. Root's planned isolated checkout CPU replay is separate and remains required. Literal preservation of separately accepted source does not itself establish combined compilation or matched native/TS/browser runtime behavior. No release rebuild, size, source-to-artifact or browser result is newly claimed here.

## Coordinator verification

Root replayed the full isolated327f2d92 tree. All seven checks returned0,
source hashes stayed stable, native video215 and scoped core839 passed.
Receipt: `/private/tmp/S48-F241-root-accepted-C3-C4b-LW9-union-327f2d92/results.json`.
This accepted composition is the next component base, with no canonical
product integration or newly built browser-runtime claim.
