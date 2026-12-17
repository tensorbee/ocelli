# F-325 review, pass 10, decode area and session, cache and packaging area

**Reviewed**: staged tree `f98b45e8f7cb3fc46f2f7d6a73272a9193b82cc9` in `/data/projects/ocelli-wt/f325`, read as `git diff --cached 5b0ca350`, with the delta since pass 9 read as `git diff 339e3672 f98b45e8`. `git write-tree` printed `f98b45e8` at the start and at the end of the pass, and `git diff --name-only` (unstaged) was empty.
**Author / reviewer**: the author is the F-325 implementer. This pass is an independent reviewer subagent that wrote none of the F-325 code, the plan or passes 1 to 9. No subagents were spawned. The worktree was not modified.
**Result**: 0 defects, 0 smells, 0 nitpicks (pass 9's decode N1 and N2 and session N1 still stand as carried nitpicks and are not re-counted)

## Acceptance challenged

- **The delta touches neither area.** `git diff --name-only 339e3672 f98b45e8` lists the three pass 9 review files and `crates/ocelli-render/src/cpu.rs` only. Both `cpu.rs` hunks (`@@ -4289` and `@@ -4353`) sit inside `mod linear_identity`, which is `#[cfg(test)]` at `cpu.rs:3555-3556`. One rewords a test rustdoc, the other adds `linear_mono_is_byte_identical_with_non_finite_samples`. No non-test code in any crate changed, so nothing either area links against changed.
- **Whether the AS_BUILT entry or the plan must mention the new NaN test.** The AS_BUILT F-325 "Tests added" paragraph (`docs/sprints/AS_BUILT.md:9637-9643`) lists test categories, not individual tests, and does not name the small-extent sweep either, so its silence on the NaN test makes no sentence false. The plan's Area B (`.claude/plans/F-325-design.md:704-706`) says the small-extent sweep pins "each neighbour flag equality comparison". The equality comparisons are the `carry.row_neighbour == row.neighbour` and `carry.column_neighbour == column.neighbour` tests at `cpu.rs:413`, `:415`, `:421` and `:438`. The mirrored arm's `carry.column_neighbour` and `column.neighbour` (`cpu.rs:439-440`) are plain boolean guards, not equality comparisons, and the new rustdoc attributes them to the NaN test and to redundancy. So the plan sentence stays true as written, and `docs/lld/render-graph.md:721-724` makes no claim about which test pins which guard. Area B is the raster reviewer's, and this was read only to answer the question put to this pass. No mutation of `cpu.rs` was run here.
- **`compact_word` exhaustively.** A standalone probe (`rustc --edition 2021 -O`) compared the function body copied from `crates/ocelli-cache/src/image.rs:519-527` against an independent reference (`!sign_negative && finite && fract == 0 && v <= 65535`, then `v as u16`) over every one of the 2^32 f32 bit patterns. Result: `mismatches 0 admitted 65536`. This covers NaN payloads, both zeros, subnormals and every value above 2^23, which the in-tree tests sample but do not sweep.
- **The 16-bit unpack fast path.** `Word16::stored_sample` (`stored_pixel.rs`) masks to Bits Stored and sign-extends from `bits_stored - 1`, PS3.5 8.1.1 and PS3.3 C.7.6.3.1. `StoredBits::new` refuses a High Bit other than `bits_stored - 1` (`stored_pixel.rs:205`), so the fast path's implicit High Bit is the only admitted one. `unpack` checks the destination and source lengths before choosing the route (`stored_pixel.rs:430-440`), so `as_chunks` never leaves a destination slot unwritten. `every_sixteen_bit_container_unpacks_identically` is exhaustive over containers, Bits Stored, representation and byte order.
- **`LutDescriptor` identity.** `Clone` is hand-written and draws a fresh `next_lut_identity()` (`lut.rs:79-91`), which is what the `PartialEq` rustdoc says. `PartialEq` compares every field except `id`.
- **`positive_percentile_window_samples` against `positive_percentile_window`.** Same `rule.step(len)`, same filter (the bit test is `v > 0.0 && v.is_finite()` on positive non-zero finite patterns), and `u32` order equals value order for positive finite f32. Pass 9 checked this too and nothing in it changed.
- **The render worker's u16 frame route.** `sampleFormatOf` refuses a missing or foreign `sampleFormat` before any length check, `expectedWireBytes` halves an f32 length the facts record has already proved is a multiple of four, and the session's `cache_frame_with_format` repeats the shape rule through `wire_shape` before `u16_words` (`session.rs:616-665`).

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `git write-tree`, `git diff --name-only` | worktree | Executed now, start and end | `f98b45e8...`, no unstaged path |
| `git diff --name-only 339e3672 f98b45e8`, hunk headers of `cpu.rs` | worktree | Executed now | three review files and `cpu.rs`, both hunks in `#[cfg(test)] mod linear_identity` |
| `cargo test -j 2 -p ocelli-pixel --lib --test auto_window_histogram --test percentile_window_samples` | fresh rsync copy of `f98b45e8`, `.rs` touched, `CARGO_TARGET_DIR=target/p3-session` | Executed now | exit 0. 59 passed 1 ignored, 5 passed 1 ignored, 13 passed |
| `cargo test -j 2 -p ocelli-cache -p ocelli-wasm --lib` | same copy | Executed now | exit 0. ocelli-cache 44 passed 1 ignored, ocelli-wasm 152 passed 2 ignored |
| `cargo test -j 2 -p ocelli-wasm --no-default-features --features decode-worker --lib --test decode_equiv --test remote_independent` | same copy | Executed now | exit 0. 38 passed 1 ignored, 1 passed, 58 passed |
| `npx vitest run` over `bulk`, `stack-decode.worker`, `stack-render.worker`, `stack-view`, `stack-workers` and `OcelliStackView` tests, node v24.23.0 | same copy, root `node_modules` symlinked | Executed now | exit 0, 6 files, 318 passed, the same count as pass 9 |
| `compact_word` against an independent reference over all 2^32 f32 patterns | standalone probe, deleted | Executed now | `mismatches 0 admitted 65536` |
| Pass 1 to 9 mutations and probes on unchanged sources | pass 9 decode and session reports | Prior receipt | not re-run, sources unchanged since |

## Defects

None.

## Smells

None.

## Nitpicks

None new. Pass 9's decode N1 (`identity_wire` growth order), decode N2 (the fallback test's parity comment) and session N1 (`cache_committed_frame`'s unreachable condition) are unchanged by the delta and remain non-blocking.

## Verified clean

- The delta is test-only and outside both areas, by file list and by the `#[cfg(test)]` boundary of both hunks.
- Every suite the request names, green on a fresh copy of the reviewed tree, with counts matching pass 9.
- No AS_BUILT, plan or LLD sentence in scope is falsified by the NaN test's absence from them.
- Fresh reads: `compact_word` (exhaustive probe), the 16-bit unpack fast path and its length and High Bit preconditions, `LutDescriptor`'s identity and equality, the percentile bit filter, the render worker's `sampleFormat` and wire-length checks, and `cache_frame_with_format`'s shape check before word conversion.

## Limitations and handoff

- Not run: `boundary.wasm.test.ts` (needs a `wasm-pack` build), `tests/auto_window.rs` (about 995 s), the ignored exhaustive and timing tests, the `stack.mjs` modes, `cpu-canvas.mjs`, the oracle and wasm size. All are on sources unchanged since their prior receipts.
- The new NaN test in `cpu.rs` was not run or mutated here. It belongs to the raster area.
- The `compact_word` probe is native `x86_64`, not `wasm32`. f32 add and subtract are IEEE 754 round-to-nearest on both, so no target difference is expected, but none was measured.
- No browser, GPU or real wasm boundary evidence is claimed. Worker and sink tests use fakes.
- A clean bounded review of the two areas on tree `f98b45e8`. It is not completed acceptance or the completion gate's verification of that tree.
- The scratch copy and the probe directory were deleted.
