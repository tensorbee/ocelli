# F-242 step 7 native, independent review pass 7

Scope: GLM's test-fix round answering pass 6's Defect 1, Nit 1 and Nit 2, on top of the coordinator's merge of the closed slice 6 session work.

## Tree

- Worktree `/private/tmp/ocelli-s48-f242-s7`. The staged tree is `73b7f069fab1c3c9d20424a4533bfe4282c63600`.
- `git diff 46f7a4a1 73b7f069` touches only `examples/folder-viewer/src/video_source.rs` (+130 -59), as the brief says.
- The tree hash was still `73b7f069` after every command, mutation and probe.

## Merge check

- `git diff d03d4c81 d78c0978` (the session's change) and `git diff 4a4e6f62 46f7a4a1` (what the merge gained) touch the same 4 files with the same stat: `headers.rs`, `session.rs`, `tests/mpeg2_session.rs` and `docs/lld/codecs.md`, 545 insertions and 198 deletions.
- For `headers.rs`, `session.rs` and `mpeg2_session.rs`, step 7's blob at `4a4e6f62` equals the base `d03d4c81`. So the merge result should be the session's blob, and it is: `46f7a4a1` and `d78c0978` hold identical blobs for all three.
- `codecs.md` differs between `46f7a4a1` and `d78c0978` only by step 7's own hunks: the rewritten "Nothing here records an available decoder" sentence and the "The targets, step 7" section. `git merge-file -p` of base `d03d4c81`, ours `4a4e6f62` and theirs `d78c0978` exits 0, and its output is byte-identical (`cmp`) to `46f7a4a1:docs/lld/codecs.md`.
- No `PICTURE_RECORD_BYTES` or `FRAME_RECORD_BYTES` is left anywhere in `crates/` or `examples/`.
- **The merge lost nothing.**

## Commands

All were run serially with `CARGO_TARGET_DIR=/private/tmp/ocelli-s48-f242-s7/target`.

| Command | Exit | Result |
|---|---|---|
| `cargo test -p ocelli-codec` | 0 | 20 binaries, all ok |
| `cargo test -p ocelli-folder-viewer --no-fail-fast` | 101 | lib 254 passed, 2 failed. These are the two expected base-tree failures, `a_body_is_inflight_while_read_and_not_twice_once_cached` and `native_source_stream_want_release_and_exact_ack_compose_with_existing_consumers`. Every integration binary passes: 1, 38, 9, 36, 162, 1, 1, 24. The test under review, `an_mpeg2_sample_packed_with_picture_start_codes_is_charged_at_its_real_heap`, passes |
| `cargo clippy -p ocelli-codec -p ocelli-folder-viewer --all-targets -- -D warnings` | 0 | clean. I touched the crate roots first |
| `cargo fmt --all -- --check` | 0 | clean |
| `python3 scripts/prose_check.py` | 0 | 1644 files clean |

The compile check against the merged codec API passes. `VideoError::structure_name` is `pub const fn` at `crates/ocelli-codec/src/video/mod.rs:367`. `Mpeg2Session::open`, `decode_to`, `demux` and the public `Frame` fields are used as the merged surface defines them.

## The at-cap fixture, checked by hand

I parsed `crates/ocelli-codec/tests/fixtures/video/mpeg2_gop4.mp4` with a separate Python script.

- `sample_one_span` reads 12 samples, sample 0 is 1,465 bytes, sample 1 is 932 bytes, and the chunk offset is 44. So sample 1 is file bytes 1,509 to 2,441, the same span pass 6 checked by hand. The helper also refuses a clip with fewer than two samples now.
- Sample 1's own start codes, by offset in the sample, are: picture `00` at 0, extension `B5` at 9, and slices `01`, `02`, `03` and `04` at 18, 266, 349 and 671. That is one picture start code.
- Writing the 8 byte header at sample offset 400 lands inside slice 3's data. The original bytes there are `91a05862b9c91abc`, with no `00 00 01` in them or across either edge. After the write the codes are the same plus a picture `00` at 400. **That is exactly 2 picture start codes.**
- The cap fires only when `starts.len() > 2` (`session.rs:1079`). So at 2 nothing is truncated and no fault is set. The bounds check keeps the rewrite inside the sample.
- Sample 2 still starts `00 00 01 00` at 2,441, so the rewrite leaves the next sample alone.
- Measured readings: clean 17,786, at cap 17,842, packed 17,842.

## Pass 6 findings

| Finding | Status |
|---|---|
| Defect 1, the test names `PICTURE_RECORD_BYTES`, which the merge deletes | **closed**. The test now asserts `native.retained_bytes() == at_cap.retained_bytes()` and `at_cap.retained_bytes() > clean.retained_bytes()`. It compiles and passes on the merged tree, and M4 and M7 both go red on the equality |
| Nit 1, the refusal pins only the structure name | **closed**. A `Mpeg2Session` opened directly on the packed bytes decodes sample 0, and its sample 1 refusal must equal the full `VideoError::Malformed { structure: "MPEG-2 video", reason: "a sample with more pictures than one frame" }`. The source's refusal is then compared through `too_many.structure_name()`. M8 now goes red in the folder viewer |
| Nit 2, the "6.2" citation and the sentence at `:1146` | **closed, with one residue (Nit 2 below)**. The citation now names QuickTime's "Chunk offset atom", which matches `mp4.rs:1142`. The sentence now parses |

## New findings

### Nit 1. The at-cap fixture's "no fault is set" is stated but not asserted here

`video_source.rs:1339` to `:1343`, and the comment at `:1211` to `:1216`.

- M12 lowers the cap's condition from `> 2` to `> 1`. It survives the folder viewer: the at-cap sample then carries the cap's fault, and the test never decodes `at_cap` sample 1.
- The codec kills M12 with 8 tests, `the_picture_cap_s_boundary_is_two_pictures_a_sample` and the field-pair tests among them. So the boundary is pinned where the cap lives.
- Optional fix: assert that `at_cap`'s sample 1 is not refused with `too_many`. Its refusal for another reason is fine, because the inserted header has no coding extension.
- Failure scenario: none while the codec's boundary test stands. The fixture's doc then claims more than this test checks.

### Nit 2. The `:1146` sentence still reads oddly, and one comment line overruns the wrap

- `video_source.rs:1146` says "The twelve-sample 64 by 64 clip frames five coded frames of ...". This uses "frames" as a verb next to the noun. "charges five coded frames" would read cleanly.
- `:1148` is 84 columns. The comment block around it wraps at about 75.
- Failure scenario: none. fmt and the prose check both pass.

## Mutations

A script applied each mutation and saved a copy of the file in the scratch directory. It ran `cargo test -p ocelli-folder-viewer --lib -- video_source::tests`, then restored the file from the saved copy and confirmed it with `cmp` (`filecmp`, non-shallow). All restores matched. I never used `git checkout`, `restore` or `stash`.

| # | File | Mutation | Result |
|---|---|---|---|
| M4 | `session.rs:1084` | `starts.truncate(2)` to `truncate(usize::MAX)`, the cap removed | **killed** at `:1217`, the equality: 24,282 against 17,842 |
| M7 | `session.rs:1084` | `truncate(2)` to `truncate(3)`, the cap raised | **killed** at `:1217`: 17,898 against 17,842 |
| M8 | `session.rs:1080` | the cap's `found.fault = Some(...)` deleted | **killed** at `:1250`, the direct-session equality. The refusal became "no picture coding extension where the specification requires one" |
| M11 (mine, test-side) | `video_source.rs` at-cap helper | rewrite offset 400 to 0, so the at-cap sample keeps one picture | **killed** at `:1217`: 17,842 against 17,786 |
| M12 (mine) | `session.rs:1079` | cap condition `> 2` to `> 1` | **survives** in the folder viewer (Nit 1). The codec kills it with 8 tests, including `the_picture_cap_s_boundary_is_two_pictures_a_sample` |
| M13 (mine) | `session.rs:600` | `retained_bytes` drops the picture-record term (`0 * pictures`) | **killed** at `:1222`, `at_cap > clean` |

## Counts

**D 0, S 0, N 2.**

## Verdict

**Clean.**

- The at-cap fixture holds exactly 2 picture start codes in sample 1 and truncates nothing.
- The test survives the merge that removed `PICTURE_RECORD_BYTES`. M4, M7 and M8 all go red in the folder viewer.
- Both nits are optional and do not block closing step 7 native.
