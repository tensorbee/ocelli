# F-242 S49 slice C, review pass 1

- Branch `work/f-242-glm-s49`, HEAD `deb9a914`, worktree `/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/f242`
- `git write-tree` before and after: `8ad6bffa03b61ecd0e49fac16fd9052118d6f640`
- Scope: `git diff HEAD~1`, AC5 (IEEE 1180 statistics) and AC13 (video module size attribution)
- Reviewer: independent, the implementer was another model

## Commands and exits

| Command | Exit |
|---|---|
| `cargo test -p ocelli-codec` (592 passed, 0 failed, 1 ignored) | 0 |
| `cargo test -p ocelli-codec --test mpeg2_idct the_ieee_1180_statistics_meet_their_limits` | 0 |
| `cargo clippy -p ocelli-codec --all-targets -- -D warnings` | 0 |
| `rustfmt --check --edition 2024 crates/ocelli-codec/tests/mpeg2_idct.rs` | 0 |
| `bin/ocelli.sh gate docs` | 0 |
| `bin/ocelli.sh gate prose` | 0 |
| `bin/ocelli.sh wasm-video` on a `git archive` of 410a747f, own target dir | 0 |
| `bin/ocelli.sh wasm-video` on a `git archive` of HEAD, own target dir | 0 |
| raw cdylib builds of tree a5b92d40 and HEAD, `-p ocelli-wasm --no-default-features --features video-worker`, `--cfg web_sys_unstable_apis`, `CARGO_PROFILE_RELEASE_STRIP=none`, with and without the wasm remap | 0 |
| `twiggy diff -f csv` over the unremapped raw builds | 0 |
| `git diff --quiet HEAD` at the end | 0 |

All target directories and source copies made for the builds were deleted. CARGO_TARGET_DIR for the tests was `ocelli-wt/target-f242`.

## AC13 re-run

Base 410a747f and tip pkg-video are both 3087206 bytes with sha256 `37348f49c2a91cc47f1a8c7d9fb2a148aadaad4eefeb54e7c2cff77120b1451b`, and `cmp` finds them identical. Confirmed.

Raw builds without the remap give 8729551 (a5b92d40) and 8974636 (tip), a delta of 245085, matching the record. With the shipped remap the same sources give 8723535 and 8968492. Spot-checks against the normalized twiggy diff: `"function names"` +67823, `.rodata` +33736, `video_query` closure +6177, `mpeg2::headers::split` +5889, `video::demux` +2836, `mpeg2::access_units` -3560 and it is the largest net shrink, `on_output` closure 4 plus `show` closure 0 +6727, the two envelope deserializers +4063, `parse_multipart` plus `compose_video_instance` +3680. All reproduce. The numbers are labelled raw bytes from unstripped builds.

## AC5 assessment

The reference IDCT in the test is independent code, a direct double sum in f64 with Annex A rounding and the -256 to 255 clip, and it does not call the implementation. The implementation is the same mathematics in f64, separable, rounded once, so an all-zero result is credible rather than a tautology. The generator matches IEEE 1180's `ieeerand` (seed 1, multiplier 1103515245, increment 12345, mask `0x7ffffffe`, divide by `2^31 - 1`, scale by `L + H + 1`, truncate, subtract L), the mask makes the 32-bit wrap equivalent to the original `long`, the generator is reseeded per condition, blocks are 10000, the FDCT clips to -2048 to 2047 and the sign pass negates the generated pixels. Peak error, peak MSE, overall MSE and peak mean error match the standard's definitions. The overall mean error does not, see D1.

## Mutation table (implementation `src/video/mpeg2/idct.rs`, copied, mutated, restored, `cmp` clean)

| ID | Mutation | Result | Caught by |
|---|---|---|---|
| M1 | round after pass one | red | level-3 row, IEEE 1180 peak error 2 (confirms the codecs.md sentence) |
| M2 | C(0) in pass two times 1.002 | red | IEEE 1180 only, peak MSE 0.063 against 0.06, peak error 1 so requirement 4 is silent |
| M3 | one cosine entry, x 0 u 1, times 1.003 | red | IEEE 1180 only, peak error 2 |
| M4 | output bias -0.005 before rounding | GREEN | nothing, overall mean error -0.0032 in all six conditions |
| M5 | output bias +0.005 before rounding | red | IEEE 1180 overall mean error 0.0031 |
| M6 | C(0) dropped in pass one | red | six of nine tests |

## Findings

### D1, Defect. The overall mean error is asserted one-sided

- `crates/ocelli-codec/tests/mpeg2_idct.rs:510`, `assert!(ome <= 0.0015, ...)`
- Trigger: an IDCT biased negative, M4.
- Expected: IEEE 1180 bounds the magnitude, `|ome| <= 0.0015`, the same way line 471 already takes `abs` for the peak mean error.
- Actual: ome -0.0032 passes in every condition and the whole suite is green.
- Smallest regression: M4, `saturate(sum * 0.5 - 0.005)`, must go red. Fix with `ome.abs() <= 0.0015`.

### D2, Defect. The input-change sentence is false

- `docs/lld/build-targets.md:1040` to `1043`, "the only video-module inputs that changed are inside `mod tests` and three comment lines in `remote.rs` ... which the identity confirms".
- Trigger: `git diff 410a747f HEAD -- crates ':!crates/*/tests/*'`.
- Expected: every changed non-test input named.
- Actual: `ocelli-pixel` is a `video-worker` dependency (`crates/ocelli-wasm/Cargo.toml:121` to `124`) and its `src/auto_window.rs` changed outside tests (the `add_frame` body moved into a new `add_counted`, a new `FrameRead` variant, a new public `auto_window_frame`), as did `src/stored_pixel.rs` and `src/lib.rs`. The byte identity shows these compile to no change in pkg-video, it does not show they are absent.
- Smallest regression: name the `ocelli-pixel` changes or delete the sentence.

### D3, Defect. The raw-delta explanation names a cause that contributes nothing

- `docs/lld/build-targets.md:1050` to `1052`, "because the raw build keeps the name and debug sections that wasm-opt strips".
- Trigger: `twiggy top` on both raw builds.
- Expected: the causes of the 245085 versus 143432 difference.
- Actual: every `.debug_*` section is the same size in both builds (`.debug_str` 857262, `.debug_info` 451342, `.debug_line` 332981, `.debug_ranges` 105704, `.debug_abbrev` 16130), so debug sections add 0 to the delta. The parts are the 67823-byte names subsection, the 2594-byte `__wasm_bindgen_unstable` section that wasm-bindgen removes, and code that wasm-opt shrinks.
- Smallest regression: drop "and debug", name the bindgen section and the wasm-opt code shrink.

### D4, Defect. The stated cause of the growth is contradicted by the attribution beside it

- `.claude/plans/F-242-design.md:468` to `469` (edited in this diff), "The growth arrived with the F-241 and F-242 shared demuxer work", and `docs/lld/build-targets.md:1039`, "with the S48 work the bullet above names", which points at line 1027's same cause.
- Trigger: the slice's own table and the normalized twiggy diff.
- Expected: the cause the measurement supports.
- Actual: `ocelli_codec::video::demux` nets +2836. The largest attributable growth is F-241's owned DICOMweb input path (`crates/ocelli-wasm/src/video/dicomweb_input.rs`, F-241): `uriparse` nets +42858 over its rows, the envelope deserializers +4063 and `parse_multipart` plus `compose_video_instance` +3680. The table's own uriparse row says "reachable in the tip build with the video DICOMweb path".
- Smallest regression: name the DICOMweb input path as the largest contributor in the plan line and in line 1039, or stop restating the demuxer cause.

### S1, Smell. The recorded build command does not reproduce the recorded numbers

- `docs/lld/build-targets.md:1043` to `1045`.
- Trigger: running the command as written.
- Expected: a command that rebuilds 8729551 and 8974636.
- Actual: it names no package, no `--no-default-features --features video-worker` and no `--cfg web_sys_unstable_apis` rustflag, and it does not say the builds were unremapped. With those three added and no remap the sizes match exactly. With the shipped remap they come out 8723535 and 8968492.
- Smallest regression: record the full command and that no remap was applied.

### N1, Nitpick. The uriparse row's label and the table order

- `docs/lld/build-targets.md:1056`. +34802 is the scheme map initializer 27636, `Scheme::clone` 5623 and `parse_authority` 1543, so the label leaves out the parser, and uriparse's full net is 42858. The rows are not in descending order (6727 follows 5889, 4063 follows 2836).

### N2, Nitpick. Unverified external attribution and a repeated check

- `crates/ocelli-codec/tests/mpeg2_idct.rs:290` to `296` attribute the six-pass shape and the generator to Lane's `ieeetest.c`. No copy of that harness or of IEEE 1180 is in the tree or the local registry, so this pass could not check it. The generator matches the standard as the reviewer knows it. The all-zero check at lines 511 to 515 runs six times on the same input inside the loop and proves nothing the first run did not.

## Counts

F-242 S49 slice C, pass 1: 4 defects, 1 smell, 2 nitpicks.

## Verdict

Not clean. D1 is a real hole in AC5 that a mutation survives. D2 to D4 are false or contradicted sentences in the new AC13 prose, and S1 leaves the attribution unreproducible from its own record. The byte identity and every spot-checked symbol number reproduce.
