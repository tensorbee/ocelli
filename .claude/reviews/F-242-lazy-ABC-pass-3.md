# F-242 lazy MPEG-2 module, slices A to C, pass 3, independent review

Reviewer: Claude, independent of the implementer (GLM). Date 2026-11-22.

## Tree

- Worktree `/private/tmp/ocelli-s48-f242-s7w`. `git write-tree` printed **`01b96b8824a7322a9b17ab4f90133c6440a9b2c4`** at the start and again at the end. The working copy equals the index (`git diff --quiet`).
- GLM's two rounds are `git diff 46cf1cf5 01b96b88`: 9 files, 517 insertions, 99 deletions.
- The codec crate and the folder viewer equal the closed step 7 index tree `644ab925` (`git diff --stat 644ab925 01b96b88 -- crates/ocelli-codec examples` lists only `more.html` and `use.html`).
- I did not redo the coordinator's measurements: pkg-video at 3,087,016 bytes, pkg-mpeg2 at 3,176,221 bytes, the 86 Location bytes, the 93-check browser run and M23. I ran no browser suite and no wasm-pack.

## Commands and exit codes

All run serially. Host used `CARGO_TARGET_DIR=.../target`. wasm32 used `.../target-wasm` with `CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS="--cfg web_sys_unstable_apis"`.

| Command | Exit | Note |
|---|---|---|
| `cargo test -p ocelli-wasm --no-default-features --features video-worker` | 0 | lib 232, committed_shape_independent 5. One more than pass 2 because the colour rule test lost its cfg gate |
| `cargo test -p ocelli-wasm --no-default-features --features mpeg2-worker` | 0 | lib 239, committed_shape_independent 5. This is also the gate's new mpeg2-worker line |
| host `cargo clippy ... --features video-worker --all-targets -- -D warnings` | 0 | |
| host `cargo clippy ... --features mpeg2-worker --all-targets -- -D warnings` | 0 | |
| wasm32 `cargo check ... --features video-worker` | 0 | |
| wasm32 `cargo clippy ... --features video-worker --no-deps -- -D warnings` | 0 | |
| wasm32 `cargo check ... --features mpeg2-worker` | 0 | |
| wasm32 `cargo clippy ... --features mpeg2-worker --no-deps -- -D warnings` | 0 | |
| `npx vitest run packages/core/src/video.test.ts packages/core/src/video.worker.test.ts` | 0 | 270 tests |
| `npx tsc --noEmit -p packages/core` | 0 | |
| `python -B -m unittest discover -s scripts/tests -p test_pin_and_size_check.py` | 0 | the worktree has no `.venv`, so I used the main checkout's interpreter |
| `python -B -m unittest discover -s scripts/tests -p test_decode_graph_check.py` | 0 | 3 tests |
| `python3 scripts/prose_check.py` | 0 | 1644 files |
| `bash -n bin/ocelli.sh` | 0 | and a shell check that `&&` carries across the comment lines in the test arm |
| `python3 scripts/guard_probe.py --only decode-graph.mpeg2-feature-absent` | 0 | red for its declared reason, control green |
| `python3 scripts/decode_graph_check.py` | 1 | the base's decode-worker drift only, nothing mpeg2 |
| `python3 scripts/guard_census.py --check-runbook`, tree, and base `46cf1cf5` from a `git archive` in a scratch repo whose `write-tree` printed `46cf1cf5` | 1 and 1 | **the tree has one line the base lacks**, see D2 |

## Pass 2 findings

| Pass 2 | Status | Evidence |
|---|---|---|
| D1 `colour.rs` divergence | **Closed** | `mod.rs` blob `85a1474a`, `colour.rs` `28c53722`, `tests/mpeg2_colour.rs` `e9213158` and `video_source.rs` `606ee84c` all equal the s7 index blobs. `video.rs:1005` calls `stream_colour(config.colour, config.container_colour)`, and the tests import `CONTRADICTS` |
| D2 colour rule at open unpinned | **Partly closed**, see D1 | `an_open_refuses_a_container_colour_box_that_contradicts_the_stream` (`video.rs:4588`) opens patched copies of the real clip. M12, M20 and X4 are all killed. Nothing pins the colour that an accepted open hands the transform. X3 survives |
| S1 sample identity | **Closed** on the host | `a_shuffled_show_order_lands_each_index_its_own_presentation_picture` (`:4387`) compares each shuffled `decode_rust` with a presentation-order `decode_to` reference. M18b is killed at sample 7 |
| S2 glue untested, browser suite not extended | **Closed** under the ruling | `video.mjs` has `PKG_MPEG2`, `/mpeg2/` and `/mpeg2clip`, plus the F-242 S2 case. The coordinator showed that case kills M23. `refuse_folder_mpeg2` still has no test, and the ruling does not ask for one. See S1 for the probe |
| S3 structure names unpinned | **Partly closed**, see S2 | The decode's past-the-table name `"MPEG-2 session"` is pinned, and M24 is killed. The open's session name (X5) and the Display text that carries the name (X7) both survive |
| S4 module capability handoff | **Closed** | The new vitest case kills M21. The ruling withdraws the note's allowance. N3 below covers the note |
| S5 suites in no gate | **Closed** | `bin/ocelli.sh:183-186` runs both feature suites in the `test` arm. N2 below covers the list text |
| S6 contradictory status sentences | **Closed** | README `:329-331`, `use.html:535` and `more.html:184` now describe the module. `git grep` finds no "waits for F-242" or "does not decode MPEG-2" outside the HLD |
| N1 stale comments | Closed | `video.rs:92-96`, `:971-974` |
| N2 Rust show skips `plan` | Open, as before | Unreachable from the shell, unchanged |
| N3 "decoder refused" wording | Closed | `"the MPEG-2 module refused {name}"` |
| N4 odd size at show | Closed | refused at open, see check 5 |
| N5 decode-graph refusal had no probe | Closed, see D2 | Probe `decode-graph.mpeg2-feature-absent` added and red. The runbook was not regenerated |

## Briefed checks

1. **D1.** Confirmed byte for byte against `git -C /private/tmp/ocelli-s48-f242-s7 show :crates/ocelli-codec/src/video/mpeg2/mod.rs`. The two-argument call and the `CONTRADICTS` import are as described.
2. **D2.** The open test patches the real `mpeg2_gop4.mp4`. Its `colr` box is at byte 11763, nclx with primaries 5, transfer 1, matrix 6 and studio range. `with_colr` rewrites matrix and flag at `at+12..14` and `at+14`, the ISO 14496-12 nclx layout. `without_display_extension` turns the four sequence display extensions (bytes 66, 3632, 6016 and 9044) into user_data (0xB2), which keeps every length. M12 and M20 are killed by this test, and so is X4, which drops the container argument. The accepted colour is not pinned (D1).
3. **Smells and nits.** Covered in the table above. GLM's reported kills of M12, M20, M18b, M24 and M21 reproduce on my run.
4. **The D2 F-241 browser case.** The replacement now refuses at the shell before the post, as `VideoControlRefused("mpeg2ModuleUrl")`. That matches ruling S4. The case still asserts that samples, shown index and presentation survive. It no longer drives a worker-side refused replacement, but waveB1c and waveB1d drive native refusals over a held source with the seed's selection and pixels surviving. So the purpose, "a refused replacement keeps the accepted source", is kept across the suite.
5. **Odd visible size.** `open_mpeg2` (`video.rs:1131-1146`) refuses an odd width or height before `Mpeg2Session::open`, with a named sentence, code 3. `with_size` packs H.262 6.2.2.1's two 12-bit fields correctly, and 63 keeps mb_width at 4. X1 and X2 are killed. The wasm path has no monochrome route, so refusing every odd MPEG-2 source is consistent with the shows it replaces.

## The probe verdict

`shownDigest()` (`video.mjs`, the F-242 S2 case) reads the canvas once, then waits up to 30 animation frames for the digest to change, and returns `before` if it never does.

**Measured on the fixture.** I decoded `mpeg2_gop4.mp4` with ffmpeg. All 12 framemd5 values differ. Converted BT.601 studio to RGBA and hashed exactly as `digest()` does (R of every fourth pixel, FNV-1a), the 12 digests are all distinct. The seeded `shuffled(12)` is `[1,3,5,7,10,4,9,0,2,6,11,8]`, and it follows the sequential pass's last show, 11. **No two consecutive shows in either pass have equal pictures.** The closest consecutive pair still differs in 763 of the 1024 sampled values, and the closest pair of any two frames in 480.

**Q1, equal consecutive pictures.** The unchanged exit cannot tell "this show's picture equals the last" from "this show never composited". So with equal consecutive pictures, a show that drew nothing would pass. That needs equal pictures, and this fixture under this order has none, so it does not arise today.

**Q1, compositing over 30 frames.** In the shuffled pass a timeout returns the previous show's digest, which differs from `digests[index]`, so the case goes red. In the sequential pass a timeout records the predecessor, and the shuffled pass then reads the true picture and goes red. A lag fails falsely red, never falsely green. The one green-by-coincidence route is a lag at index k in both passes with the same predecessor. That needs a shuffled pair `k-1 -> k`, and the order has none.

**What the probe does not prove.** The reference digests come from the same build's sequential pass. So any **consistent** wrong mapping f(index) passes both passes: decode order, an off-by-one, or any fixed permutation. The case proves that the picture under an index does not depend on history, and, through the session's own commit refusal, that the commit target is the index. It does not prove "each shown index carrying its own picture in presentation order", which is what the ruling assigns to the browser suite. The host test pins `decode_rust` against `decode_to(index)`, and `show_rust` passes one `index` to both `decode_rust` and the landing (`video_glue.rs:1031`, `:1043`), so the residual glue risk is small. The claim still overstates the case (S1).

**Verdict: sound** for history independence and stale-frame detection on this fixture and seed. **Not sound** as a presentation-order identity check. Two changes would make it sound:
- Anchor each index to an absolute reference, as AC12 does for H.264: hash the committed I420 planes in the worker against ffmpeg framemd5 of `mpeg2_gop4.mp4` per presentation index, or carry per-index canvas digests derived outside this build.
- Assert that the 12 sequential digests are pairwise distinct, so the unchanged exit stays safe if the fixture or seed changes. Better still, fail on a timeout whenever `digests[previous] !== digests[index]`.

## Findings

### Defects

**D1. The colour an accepted MPEG-2 open hands the transform is unpinned, so studio video can be converted as full range with every suite green.**
`crates/ocelli-wasm/src/video.rs:1004-1010`, tests at `:4521` and `:4588`.
X3 replaces `full_range: description.full_range` with `full_range: true` in the MPEG-2 arm of the open. All 239 mpeg2-worker tests pass. The browser S2 case cannot see it, because its digests come from the same build. No test reads a converted RGB value of an MPEG-2 frame, or the `VideoColour` an MPEG-2 open resolves.
Failure scenario: this is pass 2 D2's own scenario, reached one step later. The open refuses contradicting boxes correctly, but a refactor of the mapping hands the transform full range or another matrix. Every MPEG-2 pixel in the browser is then quietly wrong while the colour rule's tests stay green. Pass 2 asked for an open test of a box-only full-range declaration "that does not change the transform". The refusals are pinned, and the transform is not.
Remedy: a hand-computed fixture citing H.262 6.3.6 and PS3.3 C.7.6.3.1.2. Land sample 0 and read one committed RGB pixel against the BT.601 studio conversion of that sample's Y, Cb and Cr. Or, at minimum, assert the resolved `VideoColour` is matrix 6 with studio range for the fixture and for the bare-stream variant.

**D2. The guard runbook's generated probe table was not regenerated for the new probe.**
`scripts/guards/catalogue.py:10487`, `docs/runbooks/guard-verification.md`.
`guard_census.py --check-runbook` on this tree adds one line that the base `46cf1cf5` does not have: "docs/runbooks/guard-verification.md's probe table has drifted from the catalogue ... Run `python3 scripts/guard_census.py --render-runbook`". The runbook has zero mentions of `mpeg2-feature-absent`.
Failure scenario: today the `guards` gate is already red on the base's own census lines, and it runs the runbook check only when nothing else fails, so the drift is masked. When those lines are fixed, the `guards` gate refuses this tree for a table nobody regenerated. Fix: run `--render-runbook`.

### Smells

**S1. The browser S2 case's comments claim more than it proves.**
`packages/core/browser/video.mjs:3025-3026` says "a shown frame that is not the index's own picture shows in the digest". The ruling records presentation-order identity as asserted in the browser suite.
Failure scenario: a glue change that decodes a consistent wrong index, for example a decode-order lookup in `show_rust` that leaves the landing's `target` alone, passes the case, because both passes record the same wrong picture. A later reader relies on the ruling and never adds the absolute check. The remedy is in the probe verdict above.

**S2. Two halves of "refused by name" are still unpinned.**
- X5: `open_mpeg2`'s `Mpeg2Session::open` refusal (`video.rs:1144-1145`) can drop `error.structure_name()` for a literal, and every test passes. Pass 2 S3 asked for one open refusal to be asserted, for example a 4:2:2 sequence header.
- X7: `Display` for `Mpeg2(name)` (`video.rs:182`) can drop `{name}`, and every test passes. The pinned variant payload never reaches the browser's message if the format drops it.

Failure scenario: a mis-authored MPEG-2 file is refused in the browser as just "the MPEG-2 module refused", which defeats AC10's "refused by name".

### Nits

- **N1.** `video.rs:4590`: "the committed clip carries no container box" is false. The clip carries a `colr` nclx box at byte 11763 that agrees with the stream (5, 1, 6, studio). Pass 2 repeated the same error. The control's conclusion still holds, because the box agrees.
- **N2.** `bin/ocelli.sh`'s `gate --list` row still reads `"test|no|cargo test --workspace"`. That row was already stale for the icc-instrument lines, and it is now stale for the two video suites too.
- **N3.** `.claude/plans/F-242-lazy-module-design-note.md:238-241`, in the main checkout, still offers passing the mpeg2 build as `moduleUrl`. The lead amendment withdraws that, but the note does not say so.
- **N4.** Pass 2 N2, a Rust producer skipping `plan`, is unchanged and still unreachable from the shell.

## Mutations

Each file was copied to `scratchpad/f242-lazy-review-3/saved/`, mutated once by an exact single-occurrence replace, run, restored with `cp`, and confirmed with `cmp`. I used no git checkout, restore or stash. `git write-tree` printed `01b96b88` after the last one, and `git diff --quiet` was clean. Every Rust mutation ran the mpeg2-worker lib suite.

| # | Mutation | Result |
|---|---|---|
| X1 | the odd-size check becomes `if false` | **killed**, `an_odd_visible_size_refuses_at_open_by_name` |
| X2 | the odd-size check drops the height clause | **killed**, the same test, (64, 63) |
| X3 | the MPEG-2 open maps `full_range: true` | **survived** (D1) |
| M12 | the colour refusal at open becomes `.unwrap_or(None)` | **killed**, `an_open_refuses_...` |
| M20 | MPEG-2 takes the H.264 colour branch | **killed**, the same test |
| X4 | `stream_colour(config.colour, None)`, the container box ignored | **killed**, the same test |
| M18b | `decode_to` takes the sample's `decode_index` | **killed**, the shuffled test, at sample 7 |
| M24 | the decode refusal name becomes `"something"` | **killed**, `a_refused_mpeg2_decode_commits_nothing_...` |
| X5 | the open's session refusal name becomes `"something"` | **survived** (S2) |
| M21 | `loadVideo` passes `false` for `startedMpeg2` | **killed**, vitest "keeps accepting a second MPEG-2 stream ..." |
| X7 | `Display` for `Mpeg2` drops `{name}` | **survived** (S2) |

11 mutations: 8 killed, 3 survived.

## Counts

**Defects 2, Smells 2, Nits 4.**

## Verdict

**Not clean.**

GLM's rounds close pass 2 D1 exactly. `mod.rs`, `colour.rs`, the colour suite and the folder viewer equal the closed step 7 tree, byte for byte. They also close S1, S4, S5, S6, N1, N3, N4 and N5, and ruling S2. The odd size is refused at open, and the D2 F-241 browser case keeps its purpose. Every command is green except the two base-inherited checks.

The browser probe is sound against stale and late frames on this fixture and seed. It is not a presentation-order identity check.

Two defects block closing the lazy module:
- **D1:** the colour an accepted open hands the transform can be changed to full range without any test going red. That is the quietly-wrong-pixel class this repository exists to catch.
- **D2:** the runbook's probe table needs regenerating.
