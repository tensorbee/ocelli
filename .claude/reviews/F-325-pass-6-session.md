# F-325 review, pass 6, session, cache and packaging

**Reviewed**: `git diff --cached 5b0ca350` on branch `story/F-325` in `/data/projects/ocelli-wt/f325`, index tree `3e34a276e972eebf1cd878db8c28cfc2d3691371` (`git write-tree`, the same at the start and at the end of the pass). Probes and mutations ran in the copy `/tmp/claude-1000/s/417646698672/scratchpad/p6-session` (git link removed, `node_modules` linked to the canonical checkout) with `CARGO_TARGET_DIR=/data/projects/ocelli/target/p3-session` and `-j 2`. The React suite ran on Node 24.23.0 because jsdom's dependency fails to load on the default Node 20.11. The copy was deleted afterwards. The worktree was not modified.

**Author / reviewer**: The F-325 implementer wrote the tree and the pass 1 to 5 remediations. This reviewer is an independent agent that wrote none of it and wrote none of passes 1 to 5.

**Result**: 0 defects, 1 smell, 2 nitpicks.

## Acceptance challenged

- **Pass 5 D1, the AS_BUILT crate list.** `docs/sprints/AS_BUILT.md:9634-9637` now names ocelli-core (`Stored::as_le_bytes` and the `bytemuck` dependency), ocelli-dicom (the `PrimitiveValue` re-export), ocelli-render, ocelli-pixel, ocelli-cache, ocelli-viewport, ocelli-wasm, @ocelli/core, @ocelli/react and tools/bench. The staged diff's crate and package census (`git diff --cached 5b0ca350 --name-only`, first two path components) is exactly those ten plus `scripts/pin_and_size_check.py`, which is a script and not a crate or package, and the workspace `Cargo.toml` and `Cargo.lock`. The `ocelli-core` diff is `bytemuck` in `Cargo.toml` and `#[repr(transparent)]`, `NoUninit` and `as_le_bytes` in `value.rs`. The `ocelli-dicom` diff is the one `pub use dicom_core::PrimitiveValue`. Closed.
- **Pass 5 N2, the `bytes()` sentence.** `session.rs:1762-1764` now says a cache entry's `bytes()` counts its own samples, mask and table. `CommittedFrame::bytes` (`image.rs:684-699`) is `sample_count * size_of::<Stored>()` plus the mask holding plus the VOI LUT holding, and nothing for the session's plane. True. The other half of pass 5 N2, the `cache_committed_frame` doc, is still there and is carried as N1.
- **AC16, the React key cache, for the display object.** Pass 4 fuzzed the stack cache with its validity bit removed. Nobody had removed the display cache's three validity comparisons. See S1.
- **Drop-in for an `@ocelli/core` or `@ocelli/react` consumer.** `index.ts` only adds the type `SampleFormat`. `HandoffMeta.sampleFormat`, `BulkSink.commitAllocatedU16` and `SessionBulkExports.commit_cached_frame_u16` are optional. `acceptTransferredFrame` defaults an absent form to `f32`, so a consumer's own decode to render handoff is unchanged. `writeFrame` on a ticketed sink answers `UnknownOption` for a `sampleFormat` key as the base does. `warmStackDecoder` is not exported from the index. `OcelliStackView` loses only two type-only imports, and its props are unchanged. The base `optionKey` composition and the new keys were compared by reading, and the in-place mutation probe below reproduces the base's call sequence on the shipped tree. One behaviour change a consumer can observe is the lazy start of slots 1 and up, which is documented except for its refusal code (N2). A custom `decodeWorker` factory from an older build is refused at the render worker's `exactKeys`, which `public-api.md:704-706` and `typescript-packaging.md` state.
- **Fresh mutations in this area**, each reverted:
  - `commit_cached_frame_u16` passing `None` instead of the shared words to `cache_committed_frame` turns `the_cold_u16_commit_shares_one_handle_with_its_cache_entry` and `the_cold_u16_commit_draws_every_f32_commit_byte` red (`150 passed; 2 failed`).
  - `openStackDecodePool` with `eager = true` turns three `stack-workers.test.ts` tests red, the construction-failure retry, the second-connection failure retry and the warm test.
  - `warmStackDecoder` without `state.warm = false` turns three tests red across `stack-workers.test.ts` and `stack-view.test.ts`.
  - The stack cache without its `onlyFields` comparison turns `forwards an entry that gains an unknown own key in place` red.
  - The display cache without its `displayValid`, `windowValid` and `panValid` comparisons leaves every test green. See S1.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `cargo test -p ocelli-cache -p ocelli-wasm --lib -j 2` | copy of tree `3e34a276` | executed now | `44 passed; 0 failed; 1 ignored` and `152 passed; 0 failed; 2 ignored` |
| vitest over `stack-render.worker`, `stack-decode.worker`, `stack-view`, `stack-workers`, `bulk`, `OcelliStackView` (Node 24.23.0) | copy | executed now | 6 files, `317 passed` |
| M1 `commit_cached_frame_u16` with `None` words | copy | executed now | 2 FAILED, named above |
| M2 `eager = true` | copy | executed now | 3 FAILED |
| M3 warm without the once flag | copy | executed now | 3 FAILED |
| M4 stack key cache without `onlyFields` | copy | executed now | 1 FAILED |
| M5 display key cache without the three validity comparisons | copy | executed now | `13 passed`, no test red |
| P1 probe test, a display, its window and its pan each given an own `typo` key in place | copy, shipped `OcelliStackView.tsx` | executed now | passes: `setDisplay 1` is forwarded for each |
| P1 under M5, and under each comparison removed alone | copy | executed now | the probe fails for `display`, `window` and `pan` respectively |
| `python3 scripts/deviation_check.py` (worktree `.venv`) | copy | executed now | `OK: 41 deviations declared, every citation resolves` |
| `python3 scripts/prose_check.py --staged` | worktree index, read-only | executed now | `OK: voice rules clean over 32 file(s)` |
| `node --check tools/bench/src/stack_trial.mjs` | worktree | executed now | syntax ok, and `mkdir`, `writeFile`, `join` and `resolve` are imported |

## Defects

None.

## Smells

### S1, the display key cache's three validity comparisons have no test, so removing them stays green and an in-place unknown key on a display stops reaching `setDisplay`

**Where**: `packages/react/src/OcelliStackView.tsx:191-192`, `cached.displayValid === displayValid && cached.windowValid === windowValid && cached.panValid === panValid`, and the test `records the setDisplay calls across same, equal and mutated displays` (`packages/react/src/OcelliStackView.test.tsx:359`).

**What**: the display cache returns the last key when every field value and every validity bit is unchanged. The field values are compared by the existing test (zoom, pan and window mutations). The validity bits are not. With all three comparisons replaced by `true`, the React suite still reports `13 passed`. Under that mutation a same-object display that gains an own unknown key in place, for example `Object.defineProperty(display.window, "typo", { value: undefined })`, keeps its old valid key, so the `useEffect` keyed on `displayKey` (`:242-245`) never calls `setDisplay` and the core setter never refuses the typo. The base at `5b0ca350` recomputed `optionKey` on every render, which turned that display into `"invalid"` and forwarded it.

**Why it is a smell**: the shipped code is correct. The probe P1 forwards `setDisplay` for a display, a window and a pan each gaining a key in place, matching the base. But the guard is one a later edit can delete with CI green, which the microscope's section 4 names, and AC16's own named failure is "A `WeakMap` key that ignores a mutated entry". The stack side got exactly this test after a review (`forwards an entry that gains an unknown own key in place`), the display side did not, and pass 4's fuzz removed only the stack cache's validity bit.

**Evidence**: M5 and P1 above. Each comparison removed alone is caught by P1's matching case and by no shipped test.

**Scope and regression**: `@ocelli/react` consumers that hold a display object and mutate it in place, which the shipped test already treats as a supported pattern. Smallest regression: one test beside `forwards an entry that gains an unknown own key in place` that gives a held display, its window and its pan each an own unknown key in place and expects one more `setDisplay` call each.

## Nitpicks

### N1, `cache_committed_frame`'s doc still states only the f32 arm's rule (carried from pass 5 N2)

`crates/ocelli-wasm/src/session.rs:907-909` says "The samples exist only when the committed length was a multiple of four". A u16 commit's words exist whenever the length is whole words, which the shape check guarantees. The next paragraph of the same doc describes the u16 arm, so no reader is misled about what the function does.

### N2, the refusal a lazily started slot gives when its worker cannot be constructed is not in `public-api.md`

`packages/core/src/stack-workers.ts:734-756` resolves `{ ok: false, refusal: { code: "aborted" } }` when the stock factory throws while starting slot 1 or higher on first dispatch. `docs/lld/public-api.md:748-751` says later slots start on first dispatch and that an environment error still surfaces at open, which is true for slot 0, but does not say what a later start failure answers. Before F-325 every slot started at open, so such a failure threw `openStackDecodePool`. The behaviour is tested (`refuses on worker construction failure without touching render worker and retries in the same slot`) and a later fetch retries the same slot, so this is a missing sentence and not a wrong one.

## Verified clean

- Both pass 5 fixes, against the tree, as described under Acceptance.
- `session.rs`: `wire_shape` products in `u64`, `u16_words` refuses a remainder, `cache_frame_with_format` checks ticket, length, viewport, epoch, key and shape before the budget, then builds `new_u16` from a fresh `Rc` and applies F-324's carry through `peek`. `commit_current_frame` checks the shape before it clears the mask and the table. `commit_cached_frame_u16` hands the display's `Rc` to the entry. `show_resident` adopts `samples_shared()`, stashes the plane and mirrors only on big-endian. `stored_samples`, `last_frame` and `displayed_sample_count` read the handle without materializing it except where the doc says so. The four wasm exports return 1 or 0 as their docs say.
- `image.rs`: `new_u16` takes the caller's handle, `samples_shared` is a clone of the handle, and `bytes()` charges 4 bytes per sample for both forms plus mask and table, which `cache.md` states.
- `bulk.ts`: `commitOwned` refuses a u16 wire with `ExportUnavailable` on a sink without `commitAllocatedU16`, and `acceptTransferredFrame` releases the slot on any throw after the allocation, including `commitAllocatedU16`'s `InvalidValue`.
- `stack-render.worker.ts`: `sampleFormat` is a required key, `sampleFormatOf` refuses any other value with `attribute`, `expectedWireBytes` halves the facts record's f32 length, and the prefetch routes `cache_frame_u16` only for a named u16 wire.
- `stack-decode.worker.ts` (interface only): the shared `readScratch` is safe because `fetchChain` runs one `runFetch` at a time and the staged copy into the session happens before that `runFetch` settles. `warm` is `exactKeys(["kind"])` and enqueued.
- `stack-workers.ts`: lazy start, warm-once and null-worker tolerance in `close`, `disconnect`, `postRelease` and `replaceTrapped`.
- `OcelliStackView.tsx`: the stack key reproduces the base's serialisation for holes, symbols, non-enumerable keys and `-0`, and the display key reproduces the base's nested window and pan keys.
- Docs: `cache.md`, `public-api.md`, `typescript-packaging.md`, `build-targets.md` (profile lines match `Cargo.toml`, ceilings match `ci/wasm-size-budget.json` times 1.05), `benchmarks.md` and the README cine paragraph agree with the tree. The README and `feature-availability.md` figures match `benchmarks.md`'s table, which pass 5 checked against the batch record. `stack_trial.mjs` keeps the failed rows in `--out` and rethrows, as `benchmarks.md` says. D-40 and D-41 are declared and `deviation_check.py` resolves them.
- Ledgers: the BACKLOG, CURRENT_SPRINT, SPRINT_PLAN (4 stories, 3 + 1 + 1 + 2 = 7 engineer-weeks), SPRINT_TRACKER and `allocation.json` rows agree on F-325, E17.19, S53.1, 2w, All and F-322, and AS_BUILT's figures match `allocation.json`'s note.
- Voice: `prose_check.py --staged` is clean, and no added Markdown line in the diff has an em-dash or a semicolon.

## Limitations and handoff

- Not run: the ten `stack.mjs` modes, the boundary suite, `cpu-canvas.mjs`, the oracle and the wasm size check. The `build-targets.md` byte counts and the batch numbers were checked against their records, not re-measured.
- Big-endian branches were read and not executed.
- The decode worker's choice of form and the raster's compact arithmetic belong to the decode and raster areas and were reviewed here only at their interface.
- S1 needs one React test and a fresh pass over it. N1 and N2 do not block.

## REPORT

F-325 pass 6, session, cache and packaging. 0 defects, 1 smell, 2 nitpicks. Both pass 5 fixes are correct against the tree. S1: `OcelliStackView`'s display key cache compares three validity bits (`OcelliStackView.tsx:191-192`) that no test exercises. Removing them leaves the suite green, and a display, window or pan that gains an unknown own key in place then stops reaching `setDisplay`. The shipped code forwards it as the base did. N1 is pass 5's carried `cache_committed_frame` doc sentence. N2 is the missing `aborted` sentence for a lazy slot start failure.
