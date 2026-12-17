# F-325 microscope pass 8, session, cache and packaging

Reviewed tree: staged tree `7aa50b13` in `/data/projects/ocelli-wt/f325`, diff `git diff --cached 5b0ca350`. The worktree was not modified. The probes ran in a scratch copy that has been deleted.

## Result

0 defects, 0 smells, 1 nitpick.

## Pass 7 fixes, checked against the code

- **cache.md D1.** `docs/lld/cache.md` now says a commit of either form whose length is not one or three samples per pixel is refused `Shape` before anything is displayed and caches nothing. In `commit_current_frame` (`crates/ocelli-wasm/src/session.rs:735-790`) the `wire_shape` check returns `Shape` before `adopted_payload`, the mask, the VOI LUT item or `remember_frame` is touched. The same holds for `cache_frame_with_format` (`:643-650`) before any insert. "A commit with no content id is displayed and not cached" matches `commit_selected_frame`, which never reaches `cache_committed_frame`. Correct.
- **Plan D2.** `.claude/plans/F-325-design.md:877-879` now says a disagreement sends the f32 wire. This matches `stack-decode.worker.ts:445-450` (`useU16` false sends `sample_ptr` and `"f32"`) and the shipped test at `stack-decode.worker.test.ts`. Correct.
- **AC16.** It now names `forwards a display, window or pan that gains an unknown own key in place`, which exists at `packages/react/src/OcelliStackView.test.tsx:410`.
- **public-api.md N1.** It says a later slot whose stock construction throws answers its demand `aborted` and the next demand retries. This matches `postStackFetch` (`stack-workers.ts:734-756`), where `state.start` throws, the function resolves `aborted` and leaves `slot.worker` null. The shipped test `refuses on worker construction failure without touching render worker and retries in the same slot` passes and asserts the retry's `connect` with `slot: 2` and a second worker.

## AC rows naming session, cache, worker or React tests

Every name in AC8, AC9, AC10, AC13, AC14, AC15 (`defaults an absent handoff sampleFormat to f32`), AC16 and AC17 was grepped and exists, five in `session.rs` for AC8, three in `session.rs` for AC9, two in `image.rs` for AC10, seven in `stack-render.worker.test.ts`, two in `stack-decode.worker.test.ts`, one in `bulk.test.ts`, five in `OcelliStackView.test.tsx`, five in `stack-workers.test.ts` and one in `stack-view.test.ts`. The AC17 tests were read against the row: slot 0 only at open with four workers sized, eager for an explicit count, warm once on slot 0, never for a custom factory, refusal without dispatch on a construction and a connection failure.

## Probes and mutations run now

| Probe | Result |
|-------|--------|
| `cargo test -p ocelli-wasm --lib` | 152 passed, 2 ignored |
| `cargo test -p ocelli-cache --lib` | 44 passed, 1 ignored |
| vitest on `stack-workers`, `stack-render.worker`, `stack-view`, `bulk`, `stack-decode.worker` tests | 304 passed (node 20 cannot load jsdom, see limitations) |
| vitest `OcelliStackView.test.tsx` under node 24 | 14 passed |
| M1: drop `stash_plane` from `remember_u16_frame` | red: `a_u16_commit_clears_the_stale_plane_a_reader_would_answer`, `a_u16_commit_after_an_rgb_draw_never_draws_the_stale_plane` |
| M2: restrict F-324's carry in `cache_frame_with_format` to the f32 form | red: `cache_frame_u16_keeps_the_resident_frames_mask_on_a_same_content_recache`, `..._voi_lut_...` |
| P1, React drop-in: a differential probe that runs the base `5b0ca350` `stackValueKey` and `displayValueKey` beside the new ones over 300 randomised objects each, mutated in place 40 times (field values across numbers, `-0`, `NaN`, strings, null, undefined, objects, symbols, unknown string and symbol keys, holes, truncation, deleted fields, non-object entries and displays) | 0 key disagreements. With the validity comparisons removed from the new cache checks, both probes go red, so the probe discriminates |

## Composition and drop-in checks

- **`@ocelli/react`.** P1 shows the new cached keys equal the base keys for every sampled in-place mutation sequence, so the setter calls a consumer sees are unchanged. The removed `StackPoint` and `StackWindow` imports were type-only.
- **`@ocelli/core`.** `HandoffMeta.sampleFormat` and `BulkSink.commitAllocatedU16` are optional, and `SessionBulkExports.commit_cached_frame_u16` is optional. `bulk.ts` defaults an absent form to `f32`, so an existing `acceptTransferredFrame` or `writeFrame` caller is unchanged. `pool.size` is unchanged for the lazy default. `postStackRelease` and `releaseBodies` answer `false` for a never-started slot, which is right because it holds no body, and `releaseBodies` counts only `true`. The one consumer-visible break is a custom `decodeWorker` factory from another build, whose frames lack `sampleFormat` and are refused `attribute`. Both `public-api.md` and `typescript-packaging.md` state that requirement.
- **Lazy slot against the render worker.** The placeholder port's far end is closed, and `onConnect` with `slot` (`stack-render.worker.ts:1182-1218`) requires an existing port id with one port and a slot in range. The lazy activation's `connect` meets that, and the render worker posts nothing on its decode ports, so the closed placeholder drops nothing. A closed pool cannot start a lazy slot, because `poolState` throws first.
- **`compact_word`.** Worked by hand: a negative integer survives the bias round trip but `wrapping_sub` wraps past `u16::MAX`, and NaN and infinity likewise fail `u16::try_from`. Negative zero and subnormals fail the bit comparison. Values `65536..` fail `try_from`. This matches the `image.rs` tests.

## Nitpicks

### N1, `cache_committed_frame`'s doc comment describes a condition the shape check made unreachable

`crates/ocelli-wasm/src/session.rs:907-910` says the samples exist only when the commit produced "a multiple of four bytes for the f32 wire or of two for the u16 wire". F-325 added the u16 half. Both commit forms are refused `Shape` before this function unless the length is one or three samples per pixel, so the guard `displayed_sample_count() == 0` is reached only by a zero extent. The sentence is not false but names the wrong case. It does not block.

## Not exercised

- The ten `stack.mjs` modes, the boundary suite, `cpu-canvas.mjs`, the oracle and the wasm size check. Big-endian branches were read and not executed.
- `docs/lld/build-targets.md`, `benchmarks.md`, the README cine figures and the AS_BUILT figures were checked against each other in pass 7 and against the batch record in pass 5. This pass did not repeat that.
- The React suite needs node 24, because jsdom's `html-encoding-sniffer` uses `require()` of an ES module, which node 20.11 rejects. The other five suites ran under node 20.

## REPORT

F-325 pass 8, session, cache and packaging. 0 defects, 0 smells, 1 nitpick. All four pass 7 fixes match the code. Every AC test name in this area exists. A differential probe shows the React key cache equals the base keys under in-place mutation, and two session mutations go red in the u16 stale-plane and u16 carry tests.
