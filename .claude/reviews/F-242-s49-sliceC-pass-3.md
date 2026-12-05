# F-242 S49 slice C, review pass 3

- Branch `work/f-242-glm-s49`, HEAD `a8d38efc`, worktree `/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/f242`
- `git write-tree` before and after: `6b8e22b2e758cd5fee5867ee51814220a0e1bf0f`
- Scope: `git diff 92fdecbf..HEAD`, with the pass 2 answer `a8d38efc` read in full against `96f48079`
- Reviewer: independent, the implementer was another model

## Commands and exits

| Command | Exit |
|---|---|
| `git show --stat a8d38efc` (four files: the plan, the pass 2 review, `build-targets.md`, `codecs.md`) | 0 |
| `python3 scripts/prose_check.py` (voice rules clean over 2036 files) | 0 |
| `bin/ocelli.sh gate docs` (ALL GREEN, 1 gate) | 0 |
| `CARGO_TARGET_DIR=.../target-f242 cargo test -p ocelli-codec --test mpeg2_idct` (9 passed) | 0 |
| `git diff --stat 410a747f HEAD -- crates Cargo.toml Cargo.lock ':!crates/*/tests/*'` | 0 |

No wasm module was rebuilt. `a8d38efc` touches only prose and the review file, so pass 2's reproduced figures stand. `git status --short` before and after shows only the two pre-existing untracked `node_modules`.

## Pass 2 findings

| ID | Status | Evidence |
|---|---|---|
| D4 | Closed | `build-targets.md:1027` and plan `:468` now say the DICOMweb input path is "the largest attributed contributor". The rows tied to it are uriparse +42858, the envelope deserializers +4063 and `parse_multipart` plus `compose_video_instance` +3680. uriparse alone exceeds every other attributed row in the table (`.rodata` +33736 is unattributed, the next attributed row is +6727). The 67823-byte names subsection is a raw-build artefact the shipped module never carries, not a contributor to the shipped growth. The claim is now one the table supports. |
| D5 | Closed | `build-targets.md:1051` now reads "without the `--remap-path-prefix` flags `wasm_remap_config` gives the shipped build". `bin/ocelli.sh:107` to `165` composes exactly those `--remap-path-prefix` target rustflags into `WASM_REMAP`, and the `wasm-video` arm calls `wasm_remap_config` and passes `--config "$WASM_REMAP"` to wasm-pack's cargo. `.cargo/config.toml` carries no remap or rustflags, so the plain cargo build applies none, as stated. |
| N3 | Closed | `build-targets.md:1058` now attributes the name entries to "the release profile's `strip = true`". Root `Cargo.toml:233` under `[profile.release]` is `strip = true`, and the recorded command overrides it with `CARGO_PROFILE_RELEASE_STRIP=none`. wasm-opt's flags (`crates/ocelli-wasm/Cargo.toml` `[package.metadata.wasm-pack.profile.release]`) remain `-O` plus feature enables, and "code wasm-opt shrinks" is the only wasm-opt credit left. |
| N4 | Closed | The all-zero column is gone from the `codecs.md` table, and the sentence above it now says the case runs once and "the test asserts all 64 of its outputs are 0". `mpeg2_idct.rs:513` to `520` runs `idct(&[0i32; 64])` once after the condition loop and asserts `out.iter().all(\|value\| *value == 0)`. |

## Slice C text, executed

`build-targets.md` AC13 paragraphs and table:

- 3087206 against 2943774 and a 3090962 ceiling: `ci/wasm-video-size.json` `bytes` 2943774, `ceiling_bytes` 3090962. 3090962 - 3087206 = 3756, and 3087206 - 2943774 = 143432. True.
- The mpeg2 record's 3177941: `ci/wasm-mpeg2-size.json` `bytes` 3177941. True.
- `mpeg2-worker` implies `video-worker` and adds no edge: `crates/ocelli-wasm/Cargo.toml:155`, `mpeg2-worker = ["video-worker"]`. True.
- Plain video build refuses MPEG-2 with code 3 naming the MPEG-2 module: `crates/ocelli-wasm/src/video.rs:183` to `186` and the test doc at `:4191`. True.
- 410a747f is the sprint-opening base: `git log -1 410a747f` is "S49, open the sprint", one commit after tag `s48`. True.
- The non-test changed inputs since 410a747f: the diff stat lists `ocelli-pixel`'s three files, `remote.rs` (+3), `ocelli-wasm/src/video.rs` and `video/query_engine.rs` (test-module changes per pass 2), `ocelli-codec/Cargo.toml` plus `Cargo.lock` (a dev-dependency), and `ocelli-codec/examples/mpeg2_divergence.rs`. An example is not compiled into the cdylib, so it is not a video-module input and the sentence holds.
- a5b92d40 as the recorded pre-growth source checkpoint: `ci/wasm-video-size.json` `source_checkpoint` `a5b92d40a6d7...`. True.
- 8974636 - 8729551 = 245085. True. The table rows and the -3560 shrink are pass 2's reproduced figures, untouched by `a8d38efc`.

`codecs.md` IEEE 1180 section:

- The test name `the_ieee_1180_statistics_meet_their_limits` exists at `mpeg2_idct.rs:487`, and it passes.
- The generator constants 1103515245, 12345, mask `0x7ffffffe`, divisor `2^31 - 1`, and scaling by `L + H + 1` (the range width) then truncation minus L: `mpeg2_idct.rs:301` to `322`. True.
- Every table value zero: matches pass 2's `--nocapture` output, and the test is unchanged since.
- The rounding-per-pass mutation measuring peak error 2: pass 2's M1. True.

Plan "Carried to S49" AC5 and AC13 bullets (`F-242-design.md:461` to `472`): the AC5 bullet's six conditions, own generator and all-zero statistics hold. The AC13 bullet's figures and the base byte-identity hold, and its contributor sentence matches `build-targets.md`.

## Findings

### N1, Nitpick. The relative pronoun now attaches to the path rather than the growth

- `.claude/plans/F-242-design.md:468` to `469`, "The largest attributed contributor to the growth is F-241's owned DICOMweb input path, which no record attributed by symbol before this slice", and `docs/lld/build-targets.md:1027` to `1029`, "... DICOMweb input path, and no record attributed it by symbol".
- Before `a8d38efc` the subject of "attributed" was the growth ("The growth arrived with ... and was not attributed by symbol"). The rewrite makes "which" in the plan grammatically refer to the DICOMweb input path, and "it" in `build-targets.md` is ambiguous between the two. What went unattributed was the growth. Not false either way, since no record attributed the path by symbol either, so it is not counted as a defect. "and no record attributed the growth by symbol before ..." in both places removes the ambiguity.

## Counts

F-242 S49 slice C, pass 3: 0 defects, 0 smells, 1 nitpicks.

## Verdict

Clean of defects and smells. D4, D5, N3 and N4 are closed with the evidence above. Every factual sentence in the slice C text executed true against the tree. The one nitpick is an antecedent ambiguity introduced by the D4 rewrite and does not block.
