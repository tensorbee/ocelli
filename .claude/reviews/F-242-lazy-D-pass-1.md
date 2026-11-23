# F-242 lazy MPEG-2 module, slice D (step 7f, MONOCHROME2 in the browser), review pass 1

Reviewer: independent, microscope, adversarial. Nothing was fixed.

- Worktree: `/private/tmp/ocelli-s48-f242-s7w`
- Tree: `40ff2b6e11c353c25041187a8c2cdd028bea135d` (`git write-tree`, the same before and after the mutations)
- Diff: `git diff 7f44509e 40ff2b6e`, 9 files, +628 / -10

## Commands

Host runs used `CARGO_TARGET_DIR=/private/tmp/ocelli-s48-f242-s7w/target`. wasm32 runs used `target-wasm` with `CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS="--cfg web_sys_unstable_apis"`. All ran serially.

| Command | Exit |
|---|---|
| `cargo test -p ocelli-wasm --no-default-features --features video-worker` | 0 (232 passed) |
| `cargo test -p ocelli-wasm --no-default-features --features mpeg2-worker` | 0 (248 passed) |
| `cargo clippy -p ocelli-wasm --no-default-features --features video-worker --all-targets -- -D warnings` | **101** (D3) |
| `cargo clippy -p ocelli-wasm --no-default-features --features mpeg2-worker --all-targets -- -D warnings` | 0 |
| `cargo check -p ocelli-wasm --target wasm32-unknown-unknown --no-default-features --features video-worker` | 0 |
| `cargo check -p ocelli-wasm --target wasm32-unknown-unknown --no-default-features --features mpeg2-worker` | 0 |
| `cargo clippy -p ocelli-wasm --target wasm32-unknown-unknown --no-default-features --features video-worker --no-deps -- -D warnings` | 0 |
| `cargo clippy -p ocelli-wasm --target wasm32-unknown-unknown --no-default-features --features mpeg2-worker --no-deps -- -D warnings` | 0 |
| `npx vitest run` | 1 (see below) |
| `npx vitest run packages/core/src/video.test.ts` | 0 (219 passed) |
| `npx tsc --build` | 0 |
| `python3 scripts/prose_check.py` | 0 |

The vitest failures were already there. The full suite had 182 failures in 5 files on the second run, after the tsc build: page-remote 126, page-video 11, page-waveform 43, csp-policy 1 and index.test 1. The first run, before dist existed, also had 7 viewer-react files that failed to resolve `@ocelli/react`. None of these files is in the diff. I exported `git archive 7f44509e` and ran the four page and index files there, and got the same 181 failures (126 + 11 + 43 + 1). csp-policy fails on the cargo feature graph, and the diff touches no Cargo.toml. index.test fails on spline exports from `marks.ts`, which is not in the diff. I did not run the browser suite or wasm-pack.

## Findings

### D1. Defect: `has_committed_video_frame` assumes three samples, so a committed MONOCHROME2 frame counts as not committed

`crates/ocelli-wasm/src/session.rs:190-211` requires `stored_samples.len() == columns * rows * 3` (`:208`). Its doc still says "still has RGB samples". For a one-sample commit it returns false right after `land_luma` commits. I confirmed this with a temporary probe on a real `Session::open_video` session after `decode_and_land`: `has_committed=false` and `held_frame_committed=false`. The probe was removed and the file restored and checked with cmp.

Consequences:

1. **The held-frame rule does not hold for MONOCHROME2.** `video_glue.rs:951-963` uses `held_frame_committed` (`video.rs:1830-1840`). For a mono source, a second `setFrame` of the shown index never returns the held frame. It falls through, bumps the generation, re-decodes through `show_rust` and re-commits. The "return to the visible target retires the outstanding show" arm (`:960-963`) can never fire either. The pixels are the same, but the ownership-table contract every colour source keeps is gone for this one, and every re-show pays a full MPEG-2 decode from the random access point.
2. **The query refusal is accidental, and GLM's account of it is wrong.** In the real adapter path (`video.rs:575-588`) `committed_frame` is `None`. The engine therefore refuses with `FrameRefusal::FrameUnavailable` (`query_engine.rs:196-198`) and never reaches the one-sample shape check GLM cites. Both stops map to code 21, so the wire says QueryUnavailable. But it gets there through two separate three-sample assumptions, and no check knows about MONOCHROME2. The catalogue sentence for 21, "the queried frame is not the committed visible frame, so there are no samples to read" (`video.rs:230-233`), is false here. Mutations M5b and M6 show the end-to-end test `a_monochrome2_video_refuses_both_query_kinds_as_query_unavailable` passes even when the engine's shape check is changed or deleted. Only the synthetic `query_engine.rs` unit test, which forces `committed_frame: Some(FRAME)`, exercises the path GLM describes.
3. **No test notices any of this.** M10 makes the predicate accept a one-sample commit, and every slice D and held-frame test stays green.

Failure scenario: a MONOCHROME2 cine is paused on frame 5 and the app calls `setFrame(5)` again, for example on a UI refresh. The worker decodes the GOP again instead of answering the held frame. Later, someone makes `has_committed_video_frame` shape-agnostic to fix the held frame, and the query refusal then rests on the engine's shape check alone, which the end-to-end test never covers.

### D2. Defect: an odd-size MONOCHROME2 file is refused in `@ocelli/core`, against the lead's S4 ruling, with a false reason

`video.rs:1135-1146` (`open_mpeg2`) refuses every MPEG-2 source of odd visible size with "odd visible width or height, which the 4:2:0 conversion cannot halve". It does this before it looks at the declarations. `land_luma` (`video.rs:2302-2344`) takes Y from `decode_rust`'s `visible_i420` crop (`video.rs:1218`), which also refuses odd sizes. It does not use `mpeg2::output::visible_luma`, which copies any size.

The lead's amendment after the step 7 native review (S4) says "a MONOCHROME2 file of odd size plays, because it draws Y alone". `docs/lld/codecs.md` (`Sizes` bullet) says the same, and the folder viewer does play it. My probe opened `with_size(mpeg2_stream(), 63, 64)` with MONOCHROME2 declarations of 63 by 64 and got `Mpeg2("odd visible width or height, which the 4:2:0 conversion cannot halve")`. No conversion runs for this file, so the reason is false. The two targets now disagree on the same file, and the new README, use.html and more.html sentence "A MONOCHROME2 MPEG-2 instance plays in `@ocelli/core`" has no exception for odd sizes.

Failure scenario: a 63 by 64 MONOCHROME2 MPEG-2 instance plays in the folder viewer but is refused in `@ocelli/core` with a sentence blaming a 4:2:0 conversion that never runs for it.

### D3. Defect: the video-worker host clippy is red

`crates/ocelli-wasm/src/video/query_engine.rs:1120` adds `use crate::video::VideoRefusal;` to the tests module with no cfg. Its only use is the `#[cfg(feature = "mpeg2-worker")]` test at `:1733`. Under `--features video-worker --all-targets -- -D warnings` the result is `error: unused import`, exit 101, and the video-worker `cargo test` warns. One of the commands the coordinator asked for is red because of this slice.

### S1. Smell: the new docs sentence sends an instance caller to the wrong option

README:331, use.html:535 and more.html:184 say a MONOCHROME2 instance "plays in `@ocelli/core` through that module". "That module" is the one "named by the `mpeg2ModuleUrl` option". But `loadVideo` reads `mpeg2ModuleUrl` for the stream variant only (`packages/core/src/video.ts:3036-3055`). An instance always starts with `moduleUrl`, as the browser case's own comment says (`video.mjs`, "mpeg2ModuleUrl selection applies only to the stream variant"). A caller who follows the docs passes `{ moduleUrl: plain, mpeg2ModuleUrl: mpeg2, instance }` and gets the code-3 refusal "reopen the stream with the MPEG-2 module", which names a stream they did not pass. No user doc says an instance must pass the MPEG-2 build as `moduleUrl`, which is what Q3 requires.

### S2. Smell: nothing pins the displayed bytes of a MONOCHROME2 video draw through the video window

`a_monochrome2_commit_draws_through_the_monochrome_route` (`video.rs:4757-4790`) builds its session with `mpeg2_landing_session` (`video.rs:4278-4289`). That session is `StackViewport::try_identity`, not the video viewport whose LINEAR 128/256 chain actually decides the display, and the test only asserts `is_ok()`. Under M7, which range-expands the commit, the draw test stays green. The browser case reads codes by nearest level (`video.mjs:2778-2783`). It cannot tell stored-level display (16, 89, 162, 235) from range-expanded display (0, 85, 170, 255), so it does not prove "studio black stays 16 and the window decides".

The behaviour is correct today, and I checked it by hand. On `Session::open_video`, the probe drew stored 78 as RGBA (78,78,78,255), the frame's stored range 6..216 as displayed 6..216, and every pixel grey. PS3.3 C.11.2.1.2.1 with c = 128 and w = 256: x = 16 gives ((16 - 127.5) / 255 + 0.5) * 255 + 0 = 16, x = 78 gives 78, and x = 235 gives 235. The route is `draw_cpu_mono`, so `raster_into` runs over `viewport.presentation()`, the same entry and the same `LutChain` that `draw_committed_mono` uses for a stored monochrome image. There is no second copy of the LUT. The display is right but no test guards it.

### N1. Nit: `photometric` passes through without validation

`packages/core/src/video.ts:2874` and `:2908-2912`. The field is typed `"MONOCHROME2" | "YBR_PARTIAL_420"`, but `readMetadata` spreads any string through with `as VideoMetadata`. `disagreements`, right beside it, gets its shape checked.

### N2. Nit: docs that slice D made stale

- `crates/ocelli-viewport/src/commands.rs:186-191`: the `try_video` doc says its Monochrome2 chain is "a parameter container for that window and nothing else". It now draws a MONOCHROME2 video's stored values.
- `session.rs:190`: "still has RGB samples".
- `session.rs:1273`: `draw_settled_committed` names only the mono and RGB entries as what sets the shade.
- The `query_engine.rs` module doc still says only "three-channel".

### N3. Nit: the raw-open limit is not in the user docs

A raw stream open of a MONOCHROME2 MPEG-2 file stays YBR_PARTIAL_420 (`video.rs:1233-1247`, `:1677-1694`). It is drawn through the converted route with studio range expansion, so stored 16 shows as 0, while the instance open of the same file shows 16. The design records this as a limit of the raw entry, but README, use.html and more.html do not.

## The coordinator's checks

1. **Stored values.** `land_luma` commits `f32::from(byte)` for each Y byte. That is exact, with no transform and no expansion (M7 is caught). The draw goes through the one LUT chain. The hand check holds (S2), but no test guards the displayed bytes.
2. **session.rs in the plain build.** The branch (`:1232-1237`) and `committed_video_is_mono` (`:1248-1253`) are both `#[cfg(feature = "mpeg2-worker")]`. The plain video-worker wasm32 check and clippy compile clean. The tail is unchanged, so the one Location byte is a line shift from the 28 lines inserted above the later panic sites.
3. **Query refusals.** On the wire they are code 21, QueryUnavailable, but they get there by accident through `has_committed_video_frame` (D1), not through the shape check GLM cites. The same three-sample predicate breaks the held-frame rule. No histogram, auto-window or export consumer of the committed video frame exists in `ocelli-wasm`. The other committed-frame paths are shape-aware: `accept_committed_layout`, `draw_interaction` and `draw_settled_committed` follow the remembered shade, and `commit_current_frame` admits 4 or 12 bytes per pixel.
4. **Slot size.** `len = pixels * 4`. `alloc` makes exactly `len` bytes, `commit_current_frame` admits exactly `pixels * 4`, the input is `luma = planes.get(..pixels)`, which is checked, and the copy is `chunks_exact_mut(4).zip(luma)`. Nothing reads out of bounds. Every refusal releases the slot, the same way `commit_converted` does.
5. **Docs.** Not fully true: D2 (odd sizes), S1 (which option to use), N3.

## Mutations

Each one was applied to a saved copy, run with `cargo test -p ocelli-wasm --no-default-features --features mpeg2-worker -- <filters>`, then restored from the saved copy and checked with cmp. All restored, and the tree hash is unchanged.

| # | File | Mutation | Result |
|---|---|---|---|
| M1 | session.rs | draw route: `if false && self.committed_video_is_mono()` | red: draws_through_the_monochrome_route |
| M2 | session.rs | remembered shade after a mono draw set to `Converted` | red: settled redraw assertion |
| M3 | session.rs | mono branch draws `CpuShade::Rgb` | red: draws_through_the_monochrome_route |
| M5 | query_engine.rs | the FrameUnavailable or SampleShape arm maps to InvalidQuery | red: both query tests |
| M5b | query_engine.rs | only Point SampleShape maps to InvalidQuery | unit test red, **end-to-end mono query test green** (D1) |
| M6 | query_engine.rs | engine admits a one-sample buffer (`len != expected && len != pixels`) | unit test red, **end-to-end mono query test green** (D1) |
| M7 | video.rs | land_luma range-expands `(y - 16) * 255 / 219` | red: commits_the_colour_file_s_own_y_plane. The draw test stays green (S2) |
| M8 | video.rs | `monochrome2()` predicate `== 3` | red: 4 tests |
| M9 | video.rs | metadata photometric inverted | red: metadata_names_the_photometric |
| M10 | session.rs | `has_committed_video_frame` also admits a one-sample commit | **all green**, so no test pins the held-frame or query path for mono (D1) |

There was also one temporary probe test, added to `video.rs` and restored with cmp, behind D1, D2 and S2.

## Counts

Defects 3, Smells 2, Nits 3.

## Verdict

**Not clean.**
