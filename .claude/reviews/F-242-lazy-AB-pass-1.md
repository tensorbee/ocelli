# F-242 lazy MPEG-2 module, slices A and B, independent review pass 1

Reviewer: Claude, independent of the implementer (GLM). Date 2026-11-22.

## Tree

- Worktree `/private/tmp/ocelli-s48-f242-s7w`, HEAD `2c749719` (throwaway base, tree `73e285a3`).
- Staged tree under review, recorded with `git write-tree` at the start and again at the end: **`2815200be03aec66d8b765e58a4f463436fdc075`**.
- The brief named `73e285a3` as the tree. That is HEAD's tree, the base. The change is the staged tree `2815200b`, which is what this pass reviewed.
- Every command and mutation ran on a private `git archive` of `2815200b` under the scratch directory, so slice C's concurrent edits could not reach it. The archive was re-committed in a scratch repo and its `git write-tree` printed `2815200b` again. Cargo used `CARGO_TARGET_DIR=/private/tmp/ocelli-s48-f242-s7w/target`. The base `73e285a3` was archived the same way for comparisons.

## Commands and exit codes

| Command | Exit | Note |
|---|---|---|
| `cargo test -p ocelli-wasm --no-default-features --features video-worker` | 0 | lib 231, committed_shape_independent 5 |
| `cargo test -p ocelli-wasm --no-default-features --features mpeg2-worker` | 0 | lib 231, committed_shape_independent 5 |
| `cargo clippy -p ocelli-wasm --no-default-features --features video-worker --all-targets -- -D warnings` (host) | 0 | |
| the same with `--features mpeg2-worker` (host) | 0 | |
| wasm32 clippy, the gate arm's own line, `--features video-worker --no-deps -D warnings` | 101 | `slice_copy` never used, video.rs:1477. **Pre-existing**: the base fails identically at its video.rs:1394 |
| wasm32 clippy, the same with `--features mpeg2-worker` | 101 | the same pre-existing `slice_copy` error and nothing new |
| `npx vitest run packages/core/src/video.test.ts packages/core/src/video.worker.test.ts` | 0 | 267, which is 215 plus 52 |
| `npx tsc --noEmit -p packages/core` | 0 | |
| `.venv/bin/python -B -m unittest discover -s scripts/tests -p test_pin_and_size_check.py` | 0 | 51 tests |
| `python3 scripts/prose_check.py` | 0 | 1644 files |
| `python3 scripts/guard_census.py`, tree | 1 | 136 lines |
| `python3 scripts/guard_census.py`, base | 1 | 134 lines. The tree adds exactly two failures, see D1 |
| `python3 scripts/decode_graph_check.py`, tree and base | 1 and 1 | identical output, the decode-worker feature set. Pre-existing on this older base |
| `guard_probe.py --only` the five `pins.mpeg2-*` probes plus `pins.video-size-ceiling` | 0 | all six red for their declared reason, control green |
| `python3 scripts/pin_and_size_check.py` | 0 | no `--with-size`, so the mpeg2 record is not read |
| `python3 scripts/pin_and_size_check.py --with-size` on the archive, nothing built | 1 | refuses at the render pack first |

wasm-pack was not run, as instructed.

## The six checks

**1. Plain video-worker build, no code change.** Confirmed from the diff. Under `cfg(not(feature = "mpeg2-worker"))` the only code edit in `open_with_declarations` is the attribute on the unchanged `if codec == VideoCodec::Mpeg2 { return Err(VideoRefusal::Mpeg2) }`, still before `demux`. The three `use` lines, both struct fields, the struct-literal fields, `open_mpeg2` and `decode_rust` are all cfg-gated out. So a well-formed and a malformed MPEG-2 stream are both refused with code 3 before any demux, exactly as at base. M5 shows the plain-build test pins this. The Display sentence is unchanged, which is D3 below.

**2. The size check.** A missing record, an unmeasured record, and a record that carries bytes but is still marked unmeasured all refuse in `--with-size`. The second is covered by a unit test and by `pins.mpeg2-budget-unmeasured`. The third is covered by the unit test only, see N5. The placeholder cannot pass as a budget (M1 and M2 killed). Without `--with-size`, the `pins` floor gate never reads the mpeg2 record, so a tree with no pkg-mpeg2 built still passes it (exit 0 above). The `wasm` gate arm is in the floor, builds pkg-mpeg2 itself, then runs `--with-size`. With the placeholder in place it is therefore red until `--accept-mpeg2` records a real measurement, which is the intended behaviour. With pkg-mpeg2 absent, `check_mpeg2_size` returns `no .wasm found under crates/ocelli-wasm/pkg-mpeg2. Run bin/ocelli.sh wasm-mpeg2 first.` and `--accept-mpeg2` refuses the same way without writing. I checked both directly. The F-281 path scan globs `pkg*` and so already covers pkg-mpeg2, and it does not require pkg-mpeg2, only pkg and pkg-decode.

**3. Census and catalogue.** GLM's base observation is right: the base exits 1. It is not the whole picture, because the tree adds two failures of its own (D1).

**4. decode_graph_check's assertion.** It is correct: a Cargo mutation to `mpeg2-worker = ["video-worker", "dep:wgpu"]` is caught. Nothing guards it, though (D1, M4). The loop exemption is safe only because of the exact-list assertion above it.

**5. Slice B.** The refusal comes before `transferControlToOffscreen` and before the worker factory or `new Worker` (M8 killed). The four UIDs equal `codec_for_transfer_syntax`'s MPEG-2 arm at `crates/ocelli-codec/src/video/mod.rs:409-412` and the four MPEG-2 entries at `crates/ocelli-codec/src/registry.rs:49-52`. **No test pins the two lists together** (D2, M9). Instance and dicomweb inputs are untouched: `startModuleUrl` stays `moduleUrl` whenever `normalizedInput` is not a stream, and both `start` posts carry `startModuleUrl`.

**6. Docs.** See S7.

## Findings

### Defects

**D1. Slice A adds two guard-census failures of its own, and its decode_graph refusal is unguarded.**
`ci/guard-probe-budget.json:294` (`"decode-graph": 37`), `:326` (`"pins": 96`), `scripts/decode_graph_check.py:170-172`.
The census diff, base against tree, is exactly these two new lines: `decode-graph grew from 37 refusal site(s) to 38` and `pins grew from 96 refusal site(s) to 103`. Neither count was re-recorded, and the census text asks for a probe or a declaration plus a re-record in the same diff. For `pins`, five probes were added for seven new sites. The two unprobed sites are the two `no .wasm found under pkg-mpeg2` refusals, in `check_mpeg2_size` and `accept_mpeg2_budget`. For `decode-graph`, the new `mpeg2-worker must enable video-worker and nothing else` refusal has no probe and no unit test.
Failure scenario: someone edits the feature to `mpeg2-worker = ["video-worker", "dep:wgpu"]`, deletes the assertion to make it pass, and no probe or test goes red (M4). Separately, the composed sprint census cannot reach zero while these two entries are outstanding, and "base fails too" hides that they belong to this slice.

**D2. Ruling Q2 is not met: no test holds the shell's UID list equal to the Rust registry's.**
`packages/core/src/video.test.ts:460-469`, `packages/core/src/video.ts:140-145`.
The lead amendment says the list is "one named constant, held equal to the Rust registry's by a test". The vitest case compares the constant with a second hand-typed literal. Nothing reads `codec_for_transfer_syntax` or `registry.rs`.
Failure scenario: the Rust MPEG-2 arm gains or loses a UID. M9 removed `.101.1` from the Rust arm and every TS and Python suite stayed green. The shell then routes that stream to the wrong module, and the user gets a code-3 refusal or a module mismatch instead of a pre-transfer refusal by name.

**D3. The code-3 sentence names no remedy, while three comments and the public JSDoc say it does.**
`crates/ocelli-wasm/src/video.rs:165-168` (the unchanged sentence), `packages/core/src/video.ts:2902` ("the open refuses with code 3 and the remedy in the message"), `crates/ocelli-wasm/Cargo.toml:152` ("the remedy named"), `crates/ocelli-wasm/src/video.rs:3892` (test doc, "the remedy-named message").
The design note's section 2 requires the plain build's message to name the mpeg2 build. The note's verify list asks for a test of "the remedy-named message". The test asserts only `contains("F-242")`. What a caller actually reads is "MPEG-2 video has no browser decoder and is not decoded in this build, which the Rust MPEG-2 decoder story F-242 adds".
Failure scenario: a consumer opens an MPEG-2 Part 10 instance or a DICOMweb source on pkg-video, which ruling Q3 says is refused so that the caller reopens with the MPEG-2 module. Once F-242 ships, the message says the decoder has not been written yet and points nowhere near `mpeg2ModuleUrl` or pkg-mpeg2.
**This needs a lead ruling, not just a fix.** Rewording the string changes pkg-video bytes, and the byte-identity amendment allows only panic-location line fields to move. So either the comments and JSDoc are corrected to describe the sentence that ships, or the lead rules that the reword is a permitted pkg-video change with its own measured delta.

### Smells

**S1. `MPEG2_EXPORTS` is dead. The mpeg2 export check reads `VIDEO_EXPORTS`.**
`scripts/pin_and_size_check.py:871`, `:801`.
`check_video_exports(pkg, label)` always iterates `VIDEO_EXPORTS`, and the label only changes the wording. The unit tests patch `MPEG2_EXPORTS` to `()`, which therefore patches nothing that is read.
Failure scenario: slice C adds an mpeg2-only export to `MPEG2_EXPORTS`, and a pkg-mpeg2 built without it passes. M3 survived, and the check returned `[]` for a pack missing the added name.

**S2. The `decode_rust` test accepts any non-empty buffer.**
`crates/ocelli-wasm/src/video.rs:3914-3925`.
The design note's test is "`decode_rust` produces the visible I420 crop". The test asserts `!planes.is_empty()`, which does not check the length against `w*h + 2*(w/2)*(h/2)` for the visible size, and no sample against the native held frame. Index 0 is the only index exercised.
Failure scenario: a crop with width and height swapped, an off-by-one in the chroma size, or a session ignoring `index` all pass. M6 replaced the crop with `out.push(0)` and all 231 tests passed. This is a pixel-arithmetic path, so CLAUDE.md asks for a fixture with hand-computed or oracle values.

**S3. In the mpeg2 build, every decoder failure reports "is not decoded in this build".**
`crates/ocelli-wasm/src/video.rs:1079`, `:1143-1149`.
`Mpeg2Session::open`, `decode_to` and `visible_i420` errors all map to the unit `Mpeg2` variant, so a malformed stream in the module that does decode MPEG-2 gets a false reason. The comment defers this to slice C ("until the glue slice widens the variant"). It is recorded here so slice C's review checks it.
A related intermediate state: at A+B, an MPEG-2 stream given `mpeg2ModuleUrl` opens in pkg-mpeg2, and its first show then refuses code 3 through `video_glue.rs:448` (`decoder_config` is `None`). A and B must not merge to the sprint without C.

**S4. `VideoSource.open()` has no module selection and its doc now overclaims.**
`packages/core/src/video.ts:652-676`, and the doc at `:653-656`.
A source loaded on the plain module, even with `mpeg2ModuleUrl` supplied, can later `open(stream)` with an MPEG-2 UID. That posts to the plain module and gets code 3 with the F-242 sentence, while `loadVideo` refuses the same input by name before transfer. The doc says "this side adds no policy of its own", which `loadVideo` no longer satisfies.
Failure scenario: a page switching from an H.264 clip to an MPEG-2 clip in one source gets the misleading code-3 sentence from D3. Either `open` should refuse by name when the loaded module is not the mpeg2 one, or the doc should say that only `loadVideo` selects.

**S5. The `wasm` gate arm still lints only the video-worker wasm32 build.**
`bin/ocelli.sh:441-444`.
R9 says "the gate lints what ships". The arm now builds pkg-mpeg2 but runs no wasm32 `--features mpeg2-worker` clippy. Host clippy cannot reach the web-sys glue, and slice C's mpeg2 code there is exactly that glue.
Failure scenario: a wasm32-only warning in slice C's cfg-gated show branch never reaches a gate. Context: the existing wasm32 clippy line is already red at base (`slice_copy`), so this arm cannot currently pass anyway.

**S6. The first `--accept-mpeg2` erases the record's `cause`.**
`scripts/pin_and_size_check.py:925-933`.
The placeholder carries the operator decision's `cause` sentence, and design note section 4 says the record holds "the measured bytes, the tolerance and the cause sentence". `accept_mpeg2_budget` writes only `bytes`, `tolerance` and `note`. This mirrors `accept_video_budget`.
Failure scenario: the coordinator runs the accept, and the tracked record silently loses the 3,155,038 and 64,076 provenance, unless it is hand-restored into a file whose docstring says it is "never edited by hand".

**S7. The user docs do not mention the new option or its changed refusal.**
`examples/folder-viewer/src/use.html:534-535`, `README.md:770-777`.
Since slice B, an MPEG-2 `stream` without `mpeg2ModuleUrl` rejects with `VideoControlRefused` (`control: "mpeg2ModuleUrl"`) before the transfer, where it used to reject with a worker `VideoError` code 3. The use page's loadVideo sentence still lists only canvas, module URL and one input. Nothing names `bin/ocelli.sh wasm-mpeg2` or pkg-mpeg2. "@ocelli/core does not decode MPEG-2 yet" is still true at A+B, so withholding a "plays MPEG-2" claim is right. The option and its refusal are user-visible now, though, and the always-current rule says that lands with the slice. At minimum, the plan should name the slice that carries these docs.

### Nits

- **N1.** `bin/ocelli.sh:81`: the `wasm` gate description still names only "the video module" and F-241, and `gate --list` will not show the fourth pack.
- **N2.** `scripts/pin_and_size_check.py:798`: for the mpeg2 label, the missing-d.ts message still says "The video pack did not emit bindings."
- **N3.** `scripts/decode_graph_check.py:170-172`: an absent `mpeg2-worker` feature produces "must enable video-worker and nothing else". "mpeg2-worker is not a feature" would match the neighbouring wording.
- **N4.** `docs/lld/build-targets.md:986-1017` describes three wasm modules. It is due at completion, and is noted so the completion step does not miss it.
- **N5.** `scripts/guards/catalogue.py`, `_leave_mpeg2_unmeasured`: the probe's record has no `bytes`, so it cannot tell the `unmeasured` marker check from the `"bytes" not in recorded` check (M1 left the probe red). Only the unit test proves that the marker alone refuses. Planting `"bytes": 1000` beside `"unmeasured": true` would make the probe prove it too.

## Mutations

Each file was saved to `saved/` before the mutation, restored with `cp`, and confirmed with `cmp`. No git checkout, restore or stash was used.

| # | Slice | Mutation | Result |
|---|---|---|---|
| M1 | A | `check_mpeg2_size`: drop `recorded.get("unmeasured") or` | **killed** by unittest `test_mpeg2_unmeasured_record_is_refused_until_a_real_accept`. Probe `pins.mpeg2-budget-unmeasured` stayed red, see N5 |
| M2 | A | `check_size`: drop `check_mpeg2_size()` from the non-accept chain | **killed** by the same unittest and the `pins.mpeg2-*` probes |
| M3 | A | `MPEG2_EXPORTS = VIDEO_EXPORTS + ("video_decode_rust",)` | **survived** the unittests and all five mpeg2 probes. The check returns `[]` for a pack lacking the name (S1) |
| M4 | A | delete the `mpeg2 != ["video-worker"]` assertion, with Cargo mutated to add `dep:wgpu` | **survived**. Unmutated, the checker names the mutation. With the assertion deleted, nothing reports it. No probe or test targets it, and the decode-graph probe run's output is identical with and without the deletion, because its control is already red at base (D1) |
| M5 | A | plain build: `codec == VideoCodec::Mpeg2` becomes `VideoCodec::H265` under `cfg(not)` | **killed**, `refusals_name_their_reasons` panicked at video.rs:3903 |
| M6 | A | `decode_rust`: replace `visible_i420(...)` with `out.push(0); Ok(())` | **survived**, 231 of 231 passed under mpeg2-worker (S2) |
| M7 | B | selection `kind === "stream"` becomes `"instance"` | **killed**, tsc exit 2 and two vitest failures |
| M8 | B | move the selection block after `transferControlToOffscreen` | **killed** by "refuses an MPEG-2 stream by name before the canvas transfers" |
| M9 | B (Q2) | Rust `codec_for_transfer_syntax`: drop `.101.1` from the MPEG-2 arm | **survived** every TS and Python suite, 267 of 267 vitest (D2) |

## Counts

**Defects 3, Smells 7, Nits 5.**

The pass is not clean. D1 and D2 are mechanical. D3 needs a lead ruling between design note section 2 (name the remedy) and the pkg-video byte-identity amendment before anything is edited. Separately from slice A, the coordinator should know that at this base the `wasm` gate arm is already red twice before the size check: on `decode_graph_check.py` (the decode-worker feature set) and on the wasm32 clippy line (`slice_copy`). Both are pre-existing.
