# F-242 lazy MPEG-2 module, slices A and B pass 2, slice C pass 1, independent review

Reviewer: Claude, independent of the implementer (GLM). Date 2026-11-22.

## Tree

- Worktree `/private/tmp/ocelli-s48-f242-s7w`, HEAD `2c749719`, whose tree is the base `73e285a3`.
- Staged tree under review, recorded with `git write-tree` at the start and again at the end: **`1afcecd8e3f00c7342d8a57419b671e0a089824b`**.
- Every command and mutation ran on a private `git archive` of `1afcecd8` under the scratch directory `f242-lazy-review-2/tree`. I re-committed the archive in a scratch repo, and its `git write-tree` printed `1afcecd8` again, both before and after the mutations. The base `73e285a3` was archived the same way. The worktree's own `git write-tree` still printed `1afcecd8` at the end.
- I did not redo the coordinator's byte proofs: the base rebuilt byte-identical, pkg-video at 3,080,723 bytes, the 86 Location line bytes, and pkg-mpeg2 at 3,159,375 bytes.

## Commands and exit codes

| Command | Exit | Note |
|---|---|---|
| `cargo test -p ocelli-wasm --no-default-features --features video-worker` | 0 | lib 231, committed_shape_independent 5 |
| `cargo test -p ocelli-wasm --no-default-features --features mpeg2-worker` | 0 | lib 236, committed_shape_independent 5 |
| host `cargo clippy ... --features video-worker --all-targets -- -D warnings` | 0 | |
| host `cargo clippy ... --features mpeg2-worker --all-targets -- -D warnings` | 0 | |
| wasm32 `cargo check ... --features video-worker` (flag as briefed, target-wasm) | 0 | |
| wasm32 `cargo clippy ... --features video-worker --no-deps -- -D warnings` | 0 | the pre-existing `slice_copy` error from pass 1 is gone, because the tree adds `#[allow(dead_code)]` |
| wasm32 `cargo check ... --features mpeg2-worker` | 0 | |
| wasm32 `cargo clippy ... --features mpeg2-worker --no-deps -- -D warnings` | 0 | |
| `npx vitest run packages/core/src/video.test.ts packages/core/src/video.worker.test.ts` | 0 | 269 tests |
| `npx tsc --noEmit -p packages/core` | 0 | |
| `.venv/bin/python -B -m unittest discover -s scripts/tests -p test_pin_and_size_check.py` | 0 | |
| `.venv/bin/python -B -m unittest discover -s scripts/tests -p test_decode_graph_check.py` | 0 | 3 tests |
| `python3 scripts/decode_graph_check.py` | 1 | the pre-existing decode-worker drift of this base only, nothing mpeg2 |
| `python3 scripts/prose_check.py` | 0 | 1644 files |
| `python3 scripts/guard_census.py`, tree and base | 1 and 1 | **identical output, 134 lines each**. The two failures pass 1 attributed to slice A are gone |
| `guard_probe.py --only` each of the seven `pins.mpeg2-*` probes, `decode-graph.mpeg2-feature-set` and `pins.video-size-ceiling` | 0 each | each red for its declared reason, each control green |

No wasm-pack was run.

## Pass 1 findings of A and B

| Pass 1 | Status | Evidence |
|---|---|---|
| D1 census and unguarded decode-graph refusal | **Closed** | Budget re-recorded as `decode-graph` 39 and `pins` 103. The census matches the base line for line. Probes `pins.mpeg2-module-absent`, `pins.mpeg2-accept-module-absent` and `decode-graph.mpeg2-feature-set` are added and red. M4 is now killed. See N5 for one residual |
| D2 UID list held by a test that reads both | **Closed**, see S5 | `video.rs:4121` reads `video.ts` and filters `KNOWN_TRANSFER_SYNTAXES` through `codec_for_transfer_syntax`. M9 is killed from either side. The test runs only under `mpeg2-worker`, and no gate runs that suite |
| D3 remedy-named sentence | **Closed** | `video.rs:177-178`: "MPEG-2 video is not decoded in this build, reopen the stream with the MPEG-2 module". The test asserts code 3 and the phrase. The JSDoc and Cargo comments now describe it truthfully. N1 lists two stale comments left behind |
| S1 `MPEG2_EXPORTS` dead | **Closed** | `check_video_exports` now takes the list. M3b, which ignores the passed list, is killed. M3 as written in pass 1 now only extends the declared list consistently, so it is not a defect mutation any more |
| S2 `decode_rust` test too weak | **Closed** for the crop, see S1 | Length `w*h*3/2` and the first luma byte 78 are pinned. M6 is killed by four tests. The value 78 is measured from the same session rather than hand-computed, and only sample 0 is pinned |
| S3 false "not decoded in this build" reason | **Closed** | `Mpeg2(&'static str)` in the mpeg2 build, "the MPEG-2 decoder refused {name}". See S3 below for the names being unpinned |
| S4 `VideoSource.open()` has no module selection | **Closed**, see S4 | `video.ts:690-703` refuses by name before the post. M22 is killed |
| S5 gate lints only video-worker | **Closed** | `bin/ocelli.sh:446-449` adds the wasm32 mpeg2 clippy line. Both lines exit 0 |
| S6 accept erases `cause` | **Closed** | `accept_mpeg2_budget` carries the cause over. Two unit tests cover it |
| S7 user docs | **Partly closed** | The option and its refusal are documented in README, use and more. The MPEG-2 status sentences now disagree, see S6 |
| N1 gate description | Closed | `bin/ocelli.sh:81` |
| N2 "video pack" wording | Closed | uses the label |
| N3 absent-feature wording | Closed | "mpeg2-worker is not a feature", with a unit test |
| N4 LLD | Closed | `docs/lld/build-targets.md:993-1001` |
| N5 unmeasured probe | Closed | the record now plants `"bytes": 1000` beside the marker |

## Slice C checks

1. **install_candidate skips WebCodecs.** Confirmed by reading. `video_glue.rs:409-411` returns `install_rust_candidate` before `decoder_config`, `config_supported` and `VideoDecoder::new`. `install_rust_candidate` (`:516`) still runs `configure_stack_of`, closes the previous producer, refuses all outstanding waits as Superseded, and installs `Producer::Rust`. It skips the intent check, and that is sound: `open_claimed` is synchronous up to `install_candidate` in all three exports (`:1321`, `:1363`, `:1390`), and the Rust branch has no await. No host or browser test exercises any of this (S2).
2. **show's synchronous branch.** `show` (`:930-943`) chooses `Ok(None)` for `Producer::Rust`. `show_rust` (`:1016`) calls `decode_rust(index, &mut video.buffers.planes)`, then `land_planes(session, ..., landing)` with `target: index` (`:1031`), and sets `shown = Some(index)` only on success. It is correct by reading. Host tests reach only `land_planes` (S1, S2).
3. **Shared tail.** `convert_tail` (`video.rs:2188`) is the one convert under `mpeg2-worker`. `land_frame` takes it there, and `land_planes` (`:2213`) takes it then `commit_converted`. Under `cfg(not)`, `land_frame`'s arm is HEAD's text exactly, as I checked against `git show HEAD:` lines 1973-1988. `Buffers.planes` is cfg-gated out of the plain build.
4. **Stream copy dropped.** `let stream = if mpeg2.is_some() { Vec::new() } else { stream };` sits after the heads loop, which is the last reader. M14 is killed by the `sample_bytes(0).is_none()` assertion.
5. **Colour.** `stream_colour(config)` runs at open for MPEG-2 only. A contradiction maps to `Mpeg2(...)`, code 3, which matches the native `SourceError::Mpeg2` mapping in the s7 tree. The range is always false, and M13 is killed. **The open's use of the rule is not pinned at all** (D2).
6. **video_open_folder.** In the plain build, `VideoSource::open` refuses MPEG-2 before the demux. In the mpeg2 build, `refuse_folder_mpeg2` (`:578`) refuses a Raw MPEG-2 UID after the claim, the same position as the plain build's refusal. That matches. It is untested (S2).
7. **D3 and D4.** From function entry to return, the Rust show path contains no `.await`. The decoded crop, the conversion and the commit all stay in `Buffers` and the session's bulk slot in linear memory. No closure, callback or `#[wasm_bindgen]` export is added. Both hold.
8. **Structure names.** The open, the decode and the crop all map `error.structure_name()`. The invariant sites carry named static sentences. That is correct, but nothing pins it (S3).

## Findings

### Defects

**D1. The slice C copy of `colour.rs` is a different file from the reviewed one, so the two worktrees cannot both merge.**
`crates/ocelli-codec/src/video/mpeg2/colour.rs:23`, `crates/ocelli-codec/src/video/mpeg2/mod.rs:18`, `crates/ocelli-wasm/src/video.rs:1004`, `:4449-4495`.
`git -C /private/tmp/ocelli-s48-f242-s7 show :crates/ocelli-codec/src/video/mpeg2/colour.rs` (blob `28c53722`) differs from this tree's copy in every non-trivial line:
- **Signature.** s7 has `stream_colour(stream: Option<ColourDescription>, container_colour: Option<ColourDescription>)`. This tree has `stream_colour(config: &CodecConfig)`.
- **The const.** s7 exports `pub const CONTRADICTS`. This tree returns an inline literal and has no const.
- **The body.** s7 builds the result with `ColourDescription { full_range: false, ..colour }`. This tree lists all six fields explicitly. The behaviour is equivalent today.
- **The docs.** The module and function docs differ.
- **mod.rs.** s7's `mod.rs` puts `pub mod colour;` above `mod headers;` and adds a module doc line naming it. This tree puts it after `mod headers;` with no doc.
- **Callers.** s7's callers are `examples/folder-viewer/src/video_source.rs:472`, which uses the two-argument form, and `crates/ocelli-codec/tests/mpeg2_colour.rs`, which imports `CONTRADICTS` and calls the two-argument form about a dozen times. This tree has no `mpeg2_colour.rs`.

Failure scenario: integration hits an add/add conflict on `colour.rs` and a conflict in `mod.rs`. Taking s7's file breaks this tree's `video.rs:1004` and its colour test (wrong arity). Taking this tree's file breaks s7's folder viewer and the whole `mpeg2_colour.rs` suite (no `CONTRADICTS`, wrong arity). The fix belongs in this tree: take s7's blob byte for byte, then call `stream_colour(config.colour, config.container_colour)` from `video.rs`, the way the folder viewer does.

**D2. The wasm open's MPEG-2 colour rule can be removed or bypassed with every suite green.**
`crates/ocelli-wasm/src/video.rs:1003-1015`, test at `:4409`.
The only test of the rule calls `stream_colour` directly. The one open in it uses the fixture, which has no container box. M12 turns `.map_err(VideoRefusal::Mpeg2)?` into `.unwrap_or(None)`, and M20 makes MPEG-2 take the H.264 branch `config.colour.map(...)`. Both survived all 236 tests.
Failure scenario: with M20, an MPEG-2 MP4 whose stream has no sequence display extension but whose `colr` box says full range picks up the demuxer's merged `config.colour`, full range included. Per s7's own doc comment, `CodecConfig::colour` is the merged description. Studio-range Y is then expanded as full range. Every pixel is quietly wrong, instead of the file being refused at open as the lead's ruling D1 requires. A test needs to open a crafted MPEG-2 source through `VideoSource::open` with a contradicting box and assert code 3 with the contradiction's name. A second test needs a box-only full-range declaration that does not change the transform.

### Smells

**S1. Nothing pins which sample's picture lands under an index.**
`video.rs:1203`, tests at `:4305` and `:2946`.
The shuffled-order test compares the wasm path with itself, and `MPEG2_SAMPLE0_Y` is the same session's measured output at sample 0 only. M18b decodes `samples()[index].decode_index` instead of `index`, which is decode order in place of presentation order. The fixture has `-bf 2`, so the two orders differ. All 236 tests passed.
Failure scenario: cine shows B-picture clips in decode order under presentation indices, and nothing is red. AC7's frame codes close at step 8, but a cheap pin exists now: for each index n, compare the committed crop's Y bytes with `Mpeg2Session::decode_to(n)` plus `visible_i420`, called directly in the test. A per-index luma byte for samples 1 and 2 would also do.

**S2. No layer tests the slice C glue, and the browser suite was not extended.**
`video_glue.rs:409`, `:516`, `:578`, `:1016-1061`.
M23 sets `target: 0` in `show_rust`, and it survived host tests and wasm32 clippy. The install skip and `refuse_folder_mpeg2` have no test either. Slice C's plan (design note section 7) lists "the browser suite on the F-216 host over the mpeg2 module", and section 6 gives `packages/core/browser/video.mjs` a `PKG_MPEG2`. `video.mjs` is not in the diff.
Failure scenario: every MPEG-2 show commits under sample 0. The core then refuses each commit because the selection names a different slice, or draws the wrong slot, and only a manual browser run would notice. If the browser run is deferred to integration, the plan should say so and the suite change should land with this slice.

**S3. The refusal structure names are unpinned.**
`video.rs:1199-1207`, `:1132-1133`, test at `:4388`.
The refused-decode test asserts only `matches!(refusal, VideoRefusal::Mpeg2(_))`. M24 replaced the decode's `error.structure_name()` with the literal `"something"`, and it survived.
Failure scenario: a refactor drops the structure name, so a mis-authored stream refuses with a meaningless reason, which defeats AC10's "refused by name" in the browser. Assert the exact structure name the session gives for the past-the-table sample. Also assert one open refusal, for example a crafted 4:2:2 sequence header, through `VideoSource::open`.

**S4. The source's MPEG-2 capability is set by one argument nothing tests, and it contradicts the design note's caller allowance.**
`packages/core/src/video.ts:3049`, `:559`, `:690-703`.
M21 passed `false` in place of `startedMpeg2`, and all 269 vitest cases passed. The only tests construct `new VideoSource(worker, false, true)` by hand.
Failure scenario: a page loads an MPEG-2 stream and later calls `open()` with a second MPEG-2 stream on the same source. It gets `VideoControlRefused("mpeg2ModuleUrl")` from a worker that can decode it.
Separately, lazy design note section 5 says that "a caller who knows the corpus is MPEG-2 can pass the mpeg2 build directly as `moduleUrl`". Both `loadVideo` and `open()` now refuse that caller's MPEG-2 stream when `mpeg2ModuleUrl` is absent. Either the note's bullet is withdrawn, or the rule accepts it. A test is needed for the loadVideo-then-open handoff.

**S5. The test that closes pass 1 D2, like every slice C test, runs in no gate.**
`video.rs:4118-4121`, `bin/ocelli.sh:178`.
The `test` gate runs `cargo test --workspace` with default features. `mod video` compiles only under `video-worker` (`lib.rs:64`), and nothing in `bin/ocelli.sh` runs `cargo test` with `video-worker` or `mpeg2-worker`. The gap is pre-existing for video-worker, but the lead amendment says the drift "goes red", and today it goes red only on a manual run. The test's doc also says it runs "from the one native suite both builds run", while the test is `#[cfg(feature = "mpeg2-worker")]` and ran 0 tests under video-worker.
Failure scenario: someone adds a fifth MPEG-2 UID on the Rust side, `gate --sprint` is green, and the shell routes that stream to the plain module.

**S6. The MPEG-2 status sentences now contradict each other and the API doc.**
- `examples/folder-viewer/src/use.html:535`: "MPEG-2 decoding waits for F-242." That sits one paragraph after `:534`, which documents the MPEG-2 module.
- `README.md:327-328`: "`@ocelli/core` does not decode MPEG-2 yet", followed at `:772-776` by the module that carries the decoder.
- `more.html:184`: "MPEG-2 in @ocelli/core waits for the rest of F-242".
- Against all three, `video.ts`'s `open` JSDoc says such a source "decodes it by the Rust session in the worker".

The step 7 note section 8 assigns the removal of these sentences to 7e, which is this slice. Withholding a playback claim until the browser suite runs is defensible, but then the JSDoc overclaims. Making the claim is also defensible, but then the three sentences are false. Failure scenario: a reader of the use page cannot tell whether passing `mpeg2ModuleUrl` plays the stream.

### Nits

- **N1.** `video.rs:92` still says "MPEG-2 has no WebCodecs registration, and its Rust decoder is F-242", and `:971` says "the refusal names the story that adds the decoder". Neither describes the plain build's sentence now. Comments only, so no bytes move.
- **N2.** `video_glue.rs:930-943`: a Rust producer skips `plan`, so an out-of-range index would refuse as code 3 after the generation bump, not as `OutOfRange`. `video.ts:1104` refuses out-of-range indices first, so this is unreachable from the shell.
- **N3.** `video.rs:181`: the colour contradiction and the folder misroute read "the MPEG-2 decoder refused container colour box ..." and "the MPEG-2 decoder refused a folder source decoded by the local process", but no decoder ran in either case.
- **N4.** An odd visible size opens in wasm, and every show then refuses through `visible_i420`. The native ruling (pass 1 native S4) refuses at prepare. The reason is named, so only the timing differs.
- **N5.** The new decode-graph refusal "mpeg2-worker is not a feature" has a unit test but no probe. The lead amendment says "every refusal slice A adds is claimed by a probe". The census accepts it.

## colour.rs comparison

`diff` of s7's index blob against this tree's index blob exits 1. The differences are listed in D1: signature, the `CONTRADICTS` const, the struct update form, all doc text, and the `mod.rs` placement and doc line. The decision logic is the same: the `class` mapping (2 to None, 5 and 6 to 6), the `ColourSource::SequenceDisplayExtension` filter, the default of 6, the contradiction test, and `full_range: false`. On today's struct the two are behaviourally equivalent, so they are not semantically identical only because they cannot be compiled together. **This is a merge hazard, recorded as D1.**

## Mutations

Each file was saved under `saved/`, mutated once, run, restored with `cp`, and confirmed with `cmp`. The scratch repo's `git write-tree` printed `1afcecd8` after the last one. I used no git checkout, restore or stash.

| # | Slice | Mutation | Result |
|---|---|---|---|
| M3 | A | `MPEG2_EXPORTS = VIDEO_EXPORTS + ("video_decode_rust",)` (pass 1's) | passes, and that is now correct: the check reads the list, and plants and probes follow it |
| M3b | A | `check_video_exports` ignores the passed list | **killed**, `test_an_mpeg2_only_export_missing_from_the_pack_is_refused` |
| M4 | A | Cargo `mpeg2-worker = ["video-worker", "dep:wgpu"]` with the assertion deleted | **killed** by the unit test and by probe `decode-graph.mpeg2-feature-set` (exits 0, harness FAIL) |
| M6 | A | `decode_rust` pushes one byte instead of the crop | **killed**, four tests |
| M9 | A/B | Rust arm drops `.101.1` | **killed** under mpeg2-worker. Under video-worker the test does not exist (S5) |
| M9t | B | shell list drops `.101.1` | **killed**, the same test |
| M10 | C | `land_planes` commits under target 0 | **killed**, two tests |
| M12 | C | colour refusal at open becomes `.unwrap_or(None)` | **survived** (D2) |
| M13 | C | `colour.rs` keeps the stream's `full_range` | **killed**, the colour test |
| M14 | C | the source keeps its stream copy | **killed**, `sample_bytes(0).is_none()` |
| M18 | C | `decode_to(0, ...)` always | killed, but only by the past-the-table refusal test |
| M18b | C | `decode_to(decode_index)`, decode order | **survived** (S1) |
| M20 | C | MPEG-2 takes the H.264 colour branch | **survived** (D2) |
| M21 | B | `loadVideo` passes `false` for `startedMpeg2` | **survived** (S4) |
| M22 | B | `open()`'s MPEG-2 refusal disabled | **killed** |
| M23 | C | `show_rust` lands under target 0 | **survived** host tests and wasm32 clippy (S2) |
| M24 | C | decode refusal name replaced by `"something"` | **survived** (S3) |

17 mutations: 10 killed, 1 a correct pass, 6 survived.

## Counts

**Defects 2, Smells 6, Nits 5.**

## Verdict

**Not clean.**

Every pass 1 finding of A and B is closed except S7, which is partly closed and carried as S6. Slice C's code reads correctly against 1b steps 3 to 7: D3 and D4 hold, the shared tail is real, the plain `land_frame` is HEAD's text, and the stream is held once.

The two defects:
- **D1:** `colour.rs` is a divergent rewrite of the reviewed s7 file and will break one side at integration.
- **D2:** the open-time MPEG-2 colour rule, the one piece of slice C whose absence produces quietly wrong pixels, is not pinned by any test.

The smells are mostly test gaps: sample identity, the glue, structure names, the `loadVideo` handoff, and suites no gate runs. S6 is a doc inconsistency the slice owns.
