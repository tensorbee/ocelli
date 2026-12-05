# F-242 S49 slice C, review pass 2

- Branch `work/f-242-glm-s49`, HEAD `96f48079`, worktree `/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/f242`
- `git write-tree` before and after: `7809e6a07bcafe31cb998fab8b506a714e4ad191`
- Scope: `git diff 92fdecbf..HEAD`, the slice commit `deb9a914` and fix round 1 `96f48079`, AC5 (IEEE 1180 statistics) and AC13 (video module size attribution)
- Reviewer: independent, the implementer was another model

## Commands and exits

| Command | Exit |
|---|---|
| `cargo test -p ocelli-codec` (592 passed, 0 failed, 1 ignored, 21 result lines) | 0 |
| `cargo test -p ocelli-codec --test mpeg2_idct -- --nocapture` (9 passed) | 0 |
| `cargo clippy -p ocelli-codec --all-targets -- -D warnings` | 0 |
| `rustfmt --check --edition 2024 crates/ocelli-codec/tests/mpeg2_idct.rs` | 0 |
| `python3 scripts/prose_check.py` | 0 |
| `bin/ocelli.sh gate docs` | 0 |
| the recorded raw command, `RUSTFLAGS='--cfg web_sys_unstable_apis' CARGO_PROFILE_RELEASE_STRIP=none cargo build --release --target wasm32-unknown-unknown -p ocelli-wasm --no-default-features --features video-worker`, on the tip and on a `git archive` of a5b92d40, each in its own scratch target dir | 0 |
| `twiggy diff -f csv -a` and `twiggy top` over the two raw builds | 0 |

CARGO_TARGET_DIR for the tests and clippy was `ocelli-wt/target-f242`. The raw builds used target dirs in this reviewer's own scratch subdirectory. `pkg-video` itself was not rebuilt on base or tip in this pass: pass 1 rebuilt both through `bin/ocelli.sh wasm-video` and found them byte-identical at 3087206 bytes, and nothing in fix round 1 touches a video-module input.

## Pass 1 findings

| ID | Status | Evidence |
|---|---|---|
| D1 | Closed | `mpeg2_idct.rs:511` is now `assert!(ome.abs() <= 0.0015, ...)`. M4 below, pass 1's surviving mutation, now goes red at line 511 with overall mean error -0.003184. |
| D2 | Closed | `git diff --stat 410a747f HEAD -- crates Cargo.toml Cargo.lock ':!crates/*/tests/*' ...` lists eight files. The `ocelli-pixel` three are named, `remote.rs` is three comment lines, and the remaining four are test-only: `ocelli-wasm/src/video.rs` and `video/query_engine.rs` change only inside `mod tests`, and `ocelli-codec/Cargo.toml` plus `Cargo.lock` add `serde_json` as a dev-dependency, which a cdylib build does not compile. The sentence now says the identity shows no compiled difference, not no change. |
| D3 | Closed | Debug sections dropped from the cause. `twiggy top` on both raw builds: `.debug_str` 857262, `.debug_info` 451342, `.debug_line` 332981, `.debug_ranges` 105704 in both, `__wasm_bindgen_unstable` 684635 against 687229 (2594), names subsection +67823 in the diff. The bindgen section and the code shrink are now named. See N3 for the name-stripping attribution. |
| D4 | Open, narrowed | See D4 below. The sentence moved from the demuxer to the DICOMweb path, but now states that path as the whole cause. |
| S1 | Closed | The recorded command now names the package, the feature selection, the cfg and the strip override. Run as written, it reproduces 8974636 (tip) and 8729551 (a5b92d40) exactly. See D5 for the false label on the remap it omits. |
| N1 | Closed | The uriparse row is relabelled with its full net +42858, reproduced, and the rows are now in descending order. |
| N2 | Closed in part | The all-zero case runs once after the loop (`mpeg2_idct.rs:513` to `520`). The attribution to Lane's `ieeetest.c` remains uncheckable from the tree, as pass 1 said, and is not counted. |

## AC5 assessment

Every statistic the test asserts is checked against the limits transcribed in `docs/lld/codecs.md` and the test header: peak error `ppe <= 1.0`, peak mean square error `pmse <= 0.06`, overall mean square error `omse <= 0.02`, peak mean error `pme <= 0.015` over `site_mean.abs()`, overall mean error `ome.abs() <= 0.0015`, now two-sided. The all-zero input asserts all 64 outputs 0. The ranges are (-256, 255), (-5, 5), (-300, 300) each with sign +1 and -1, 10,000 blocks each, the generator reseeded at 1 per condition, multiplier 1103515245, increment 12345, mask `0x7ffffffe`, divisor `2^31 - 1`, scaled by `L + H + 1`, truncated, minus L, pixels filled row-major and multiplied by the sign. The FDCT clips to -2048 to 2047 and the reference IDCT rounds and clips to -256 to 255. The per-site means divide by the block count and the overall means average the 64 sites. The reference does not call the implementation.

`--nocapture` prints, for all six conditions, peak error 0, peak mean square error 0.000000, overall mean square error 0.000000, peak mean error 0.000000 and overall mean error 0.000000, which is every value in the `codecs.md` table.

## Mutation table

Implementation `src/video/mpeg2/idct.rs` and test `tests/mpeg2_idct.rs`, each mutated by `sed`, run, and restored with `git checkout --`. `git status --short` afterwards shows only the two pre-existing untracked `node_modules`.

| ID | Mutation | Result | Caught by |
|---|---|---|---|
| M1 | pass one `*slot = (sum * 0.5).round()` | red | level-3 row and IEEE 1180 line 507, peak error 2, pmse 0.2048, omse 0.19795. Confirms the `codecs.md` sentence's peak error of 2 |
| M4 | `saturate(sum * 0.5 - 0.005)` | red | IEEE 1180 line 511 only, overall mean error -0.003184. Green in pass 1 |
| M7 | `saturate`'s `value.round()` to `value.trunc()` | red | level-3 row, level-8 row, IEEE 1180 line 508, pmse 0.5108 |
| A1 | `ome.abs() <= 0.0015` to `>` | red | line 511 |
| A2 | `ppe <= 1.0` to `>` | red | line 507 |
| A3 | all-zero `*value == 0` to `!= 0` | red | line 517 |

## AC13 re-run

Raw builds from the recorded command: tip 8974636, a5b92d40 8729551, delta 245085. Normalized twiggy diff, all reproduce: names subsection +67823, `.rodata` +33736, uriparse net +42858 (scheme map initializer 27636, `Scheme::clone` 5623), `video_query` closure 6177, `mpeg2::headers::split` +5889, `on_output` closure 4 3481 plus `show` closure 0 3246 = 6727, `parse_multipart` plus `compose_video_instance` +3680, `video::demux` +2836, `mpeg2::access_units` -3560.

## Findings

### D4, Defect. The growth is now attributed wholly to a path the table shows as about a fifth of it

- `docs/lld/build-targets.md:1027`, "The growth arrived with F-241's owned DICOMweb input path", and `.claude/plans/F-242-design.md:468` to `469`, the same sentence.
- Trigger: the slice's own table and the normalized twiggy diff.
- Expected: a causal sentence the attribution supports. Pass 1 asked for the DICOMweb path to be named as the largest contributor.
- Actual: the rows tied to that path are uriparse +42858, the envelope deserializers +4063 and `parse_multipart` plus `compose_video_instance` +3680, about 50.6 kB of a 245085-byte raw delta, or of about 177 kB once the 67823-byte names subsection is removed. The same table carries `.rodata` +33736 unattributed, `mpeg2::headers::split` +5889, which is F-242 code, and the `video_glue` closures. a5b92d40 to 410a747f spans 942 commits. "Arrived with" in the singular claims a sole cause the measurement does not show.
- Smallest regression: say the DICOMweb input path is the largest attributed contributor, or state the attributed share, in both places.

### D5, Defect. The omitted remap is called a wasm-opt step, and it is not one

- `docs/lld/build-targets.md:1050`, "built without the wasm-opt remap the shipped build applies".
- Trigger: `bin/ocelli.sh:107` to `165` (`wasm_remap_config`) and `:853` to `856` (`wasm-video`).
- Expected: the remap named as what it is.
- Actual: the remap is a set of rustc `--remap-path-prefix` target rustflags that `wasm_remap_config` composes and `wasm-video` passes through `--config`. wasm-opt applies no remap, and its flags in `crates/ocelli-wasm/Cargo.toml:38` to `46` are `-O` and the feature enables. A reader reproducing with the remap would look in the wrong tool. The numbers are unaffected, since a plain cargo build applies no remap.
- Smallest regression: "built without the `--remap-path-prefix` rustflags the shipped build's `wasm_remap_config` adds".

### N3, Nitpick. Name stripping attributed to wasm-opt

- `docs/lld/build-targets.md:1055` to `1056`, "the 67823 bytes of function-name entries that wasm-opt strips". The shipped release profile has `strip = true` (`Cargo.toml:233`), which removes the name section at link, as `build-targets.md:1028` itself says ("a release build strips names"), and the raw builds differ from it by `CARGO_PROFILE_RELEASE_STRIP=none`. "That the release profile's strip removes" matches the command beside it.

### N4, Nitpick. The all-zero column repeats one result six times

- `docs/lld/codecs.md`, the IEEE 1180 table's last column. The prose above it and the test now say the case runs once on an input every condition shares, but the column records "all 64 outputs 0" in each of the six rows, the same repetition pass 1's N2 removed from the test. The test prints no line for it, so the cell is an assertion outcome rather than a printed value. One sentence under the table would carry it.

## Counts

F-242 S49 slice C, pass 2: 2 defects, 0 smells, 2 nitpicks.

## Verdict

Not clean. AC5 is now sound: D1 is closed, every Annex A statistic is asserted two-sided where the standard bounds a magnitude, every recorded value matches `--nocapture`, and implementation and assertion mutations go red. AC13's numbers all reproduce from the recorded command. What remains is prose. D4 overstates the cause the attribution supports, and D5 mislabels the remap that S1's fix says was omitted.
