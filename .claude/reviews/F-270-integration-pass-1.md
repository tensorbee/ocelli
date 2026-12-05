# F-270 review, integration pass 1

**Reviewed**: merge commit `b2a9a3e41fb56e53b339b1effc4226b066733647` on `work/f-270-s49`, parents `7c458349` (S49 tip) and `9abe766f` (S48 candidate), merge base `bcb40b67`. Worktree `/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/f270`, clean, `git write-tree` = `fd9d53a38315e40f619b1a3df800edaa50f89267`.
**Author / reviewer**: merge by the coordinator. Reviewer is an independent Claude subagent that authored none of the S48 code or this merge. The S48 code itself was not re-reviewed from scratch.
**Result**: 1 defect, 0 smells, 0 nitpicks

## Acceptance challenged

- Merge resolution of the two hand-resolved files against both parents.
- Auto-merged pin script and its test against an independent `git merge-file` recomputation.
- AC11 (shipped size unchanged, no `ritk-codecs` edge in either wasm module) against the merged tree's real dependency graph and a real built decode module, base and tip built identically.
- AC6 upper clamp, by one mutation on a scratch copy of the merged tree.
- User docs and the codecs LLD F-270 section against the merged tree.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|---|---|---|---|
| `git show b2a9a3e4 --cc`, `git diff 7c458349 b2a9a3e4 --stat` | merge | now | 123 files, 5403 insertions, 340 deletions. Only the plan and the LLD carry combined hunks |
| `git merge-file -p` ours base theirs for the plan and `docs/lld/codecs.md`, diffed against the merged blob | blobs of 7c458349, bcb40b67, 9abe766f, b2a9a3e4 | now | exit 1 (one conflict each). Plan resolution is the union, S49's carry after the candidate's amendments, plus one coordinator-added section. LLD header resolution is the union of both F-ID lists with date 2026-11-24. Every other line equals the automatic merge |
| line-set diff of each parent against the merged file | same | now | No parent line is missing except lines the other side rewrote, and one blank line |
| `git merge-file -p` for `scripts/pin_and_size_check.py` and `scripts/tests/test_pin_and_size_check.py` | same | now | exit 0, byte-identical to the merged blob |
| `python3 scripts/pin_and_size_check.py` | merged tree, no flags | now | exit 0, `OK: wasm-bindgen, wgpu pinned exactly`. Runs the pins and `check_ritk_vendor`. No `--with-size`, no pkg directories exist in the worktree |
| `cargo test -p ocelli-codec` | merged tree, `CARGO_TARGET_DIR=.../target-f270-review`, debug | now | exit 0, 20 test binaries, 591 passed, 0 failed, 0 ignored. `tests/jpeg2000.rs` 27 passed |
| `cargo tree -p ocelli-wasm -e normal --target wasm32-unknown-unknown --prefix none` default, `--features video-worker`, and `--no-default-features --features decode-worker` | merged tree | now | render 0 `ritk` lines, video 0, decode-worker reaches `ritk-codecs v0.6.0` |
| `git show bcb40b67:crates/ocelli-wasm/Cargo.toml` | candidate base | now | `decode-worker = []` there, so the edge is S48's F-202 (`ocelli-codec/image`) |
| `wasm-pack build crates/ocelli-wasm --target web -- --no-default-features --features decode-worker` with the four `bin/ocelli.sh` remap prefixes, out-dir in scratch, separate target subdirs | 7c458349 via `git archive`, and the merged worktree | now | both exit 0. Base 2410896 bytes, equal to `ci/wasm-decode-size.json`, which validates the build recipe. Merged 2415061 bytes, +4165 (0.173 percent), inside the 5 percent tolerance |
| mutation: unsigned upper clamp in `restore_clamped_sample` widened to `i64::MAX`, `cargo test -p ocelli-codec --test jpeg2000` | scratch copy of b2a9a3e4 | now | exit 101, 7 failed including `f270_unsigned_clamp_decodes_to_the_openjpeg_bytes`. The worktree source was not touched |
| `python3 scripts/prose_check.py` | merged tree | now | exit 0, 1999 files clean. Merge-added lines carry no semicolon and no em-dash |
| `git diff --stat 9abe766f b2a9a3e4 -- vendor` | | now | empty, so every vendored file is byte-identical to the reviewed candidate |
| `git diff bcb40b67 7c458349 -- Cargo.lock` name and version lines | | now | none changed. `ritk-codecs` closure is `anyhow` and `jpeg-decoder`, unchanged |

## Defects

### D1, AC11 and the plan's boundary line are false on the merged tree

**Where**: `.claude/plans/F-270-design.md:439` (AC11) and `.claude/plans/F-270-design.md:501`.
**What**: AC11 says the decode-worker variant of `cargo tree` shows no edge to `ritk-codecs`, "so neither wasm budget moves". Line 501 says neither `ocelli-wasm` nor `ocelli-native` reaches `ritk-codecs`. S48's F-202 gave `decode-worker` the `ocelli-codec/image` forward, which carries `dep:ritk-codecs` (`crates/ocelli-codec/Cargo.toml:38-48`, `crates/ocelli-wasm/Cargo.toml` `decode-worker`). F-249's remote route registers `register_jpeg2000_decoders` in the wasm decode module (`crates/ocelli-wasm/src/remote.rs`). So F-270's vendored decoder now ships in `pkg-decode`.
**Trigger**: `cargo tree -p ocelli-wasm -e normal --target wasm32-unknown-unknown --prefix none --no-default-features --features decode-worker | grep ritk`.
**Expected**: no line, per AC11. **Actual**: `ritk-codecs v0.6.0 (.../vendor/ritk-codecs-0.6.0)`.
**Why it is wrong**: a false claim in a plan is a defect under microscope section 3. AC11's own verification command now fails as written, and its "budget does not move" premise is measured false: the decode module grows 4165 bytes from 2410896 to 2415061. The growth is inside `ci/wasm-decode-size.json`'s 5 percent tolerance, so no gate goes red and no re-baseline is forced, which is exactly why the stale claim would survive.
**Scope and regression**: present on the merged HEAD only, true at the candidate's base. Affected consumers are the decode worker's remote JPEG 2000 route and the decode size record. Smallest remediation: amend AC11 to the merged graph, record the measured decode-module delta through `bin/ocelli.sh wasm-decode` and `pin_and_size_check.py --with-size` in the end-of-sprint measurement batch, and correct line 501. No code change. My measurement used a scratch out-dir and my own copy of the remap prefixes, and the base reproducing the record exactly is the evidence it matches the gate's build.

## Smells

None.

## Nitpicks

None.

## External, not counted against F-270

- `docs/lld/codecs.md:880-893`, the JPEG XL section "The forward wasm cost, which no shipped module pays today", says neither `ocelli-wasm` nor `ocelli-native` reaches `ocelli-codec`. That is false since S48's F-202 and predates this merge. Not in F-270's material. Whether it is already carried was not checked. Owner is the coordinator.

## Verified clean

- Merge resolution. The plan keeps every candidate amendment, then S49's "Carried to S49" section, then a coordinator-added "Operator ruling on measurement order" section. That section matches the S49 ruling text recorded at `.claude/plans/F-246-design.md:8-19` on 7c458349, and `410a747f` holds no F-270 code. The LLD header is the union of both lists. Nothing from either parent is dropped.
- The pin script and test are a mechanical three-way merge. S48's F-202, F-249 and F-281 additions (decode exports, `check_wasm_paths`, video and mpeg2 checks) and F-270's hash rows, provenance hash and probe file swap to `tag_tree.rs` all survive, and the pin check passes.
- Composition on the codec. S48's only edit to `crates/ocelli-codec/src/jpeg2000.rs` is the registration `Capability::Stream` arm. `tests/jpeg2000.rs` is declared with `required-features = ["image"]`, so S48's `image` gating does not break it. `corpus/decode-digests.tsv` digests come from the Python reference decoders, not from Ocelli, so F-270 does not stale them. Render and video modules have no `ritk-codecs` edge, so their records cannot move from F-270.
- AC6 upper clamp still guarded on the merged tree, by the mutation above.
- Docs. README.md:353, use.html:611 and 708, and more.html:578 mention JPEG 2000 only for fragment splitting, registration and the UID table, and each is true against the merged tree. None states an irreversible-decode bound, so none is false. The LLD F-270 section (`docs/lld/codecs.md:91` onward) describes vendored code that is byte-identical to the candidate, and its "Quiet AC12 remains unacquired" is still true.

## Limitations and handoff

- Not run: `bin/ocelli.sh gate vendor-tests` (another process owns it), `cargo test -p ritk-codecs`, release-profile codec tests, clippy, the wasm32 Node adapter harness, the folder-viewer preview test at `examples/folder-viewer/tests/preview.rs:1516` (lossless `.90`, which E-7 leaves exact), browser or GPU paths, and `pin_and_size_check.py --with-size`.
- AC12 remains open for the end-of-sprint measurement batch. The decode-module size from D1 belongs in the same batch.
- README, use.html and more.html carry no F-270 sentence yet. That is owed at `/complete-feature` step 10 and is not a finding here.
- Next owner: implementation amends the plan for D1, then a fresh independent pass reviews the amendment.
