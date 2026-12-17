# F-325 review, pass 7, session, cache and packaging

**Reviewed**: `git diff --cached 5b0ca350` on branch `story/F-325` in `/data/projects/ocelli-wt/f325`, index tree `073b6040d4f9abc48fb7c0f638fefaf60703728b` (`git write-tree`, the same at the start and at the end of the pass, no unstaged tracked changes). Probes and mutations ran in the copy `/tmp/claude-1000/s/417646698672/scratchpad/p7-session` (git link removed, every `.rs` touched, `node_modules` linked to the canonical checkout) with `CARGO_TARGET_DIR=/data/projects/ocelli/target/p3-session` and `-j 2`. Vitest ran on Node 24.23.0. The copy was deleted afterwards. The worktree was not modified.

**Author / reviewer**: The F-325 implementer wrote the tree and the pass 1 to 6 remediations. This reviewer is an independent agent that wrote none of it and none of passes 1 to 6.

**Result**: 2 defects, 0 smells, 3 nitpicks.

## Acceptance challenged

- **Pass 6 S1, the display key cache's validity bits.** The new test `forwards a display, window or pan that gains an unknown own key in place` (`packages/react/src/OcelliStackView.test.tsx:410`) passes on the shipped tree. Each of `cached.displayValid === displayValid`, `cached.windowValid === windowValid` and `cached.panValid === panValid` (`OcelliStackView.tsx:191-192`) replaced alone with `true` turns it red with the matching case named (`display: expected [] to deeply equal [ 'setDisplay 1' ]`, then `window:`, then `pan:`), and all three replaced together turns it red too. Every other test stays green under each mutation, so this test is the guard. Closed.
- **Pass 6 N1, the `cache_committed_frame` rustdoc** (`session.rs:906-910`). It now says the samples exist only when the commit produced a whole frame, a multiple of four bytes for f32 or of two for u16. On the u16 path `commit_current_frame` refuses any length other than `wire_shape`'s `pixels * 2` or `pixels * 6` before `remember_u16_frame`, which sets `displayed = U16(words)` with `words.len() = len / 2`, and `displayed_sample_count` reads `CompactSamples::len`. So a u16 commit that reaches `cache_committed_frame` always holds whole words, and the sentence is a true necessary condition. Closed.
- **F-324 carry on the u16 prefetch.** The plan says the two `cache_frame_u16_keeps_..._on_a_same_content_recache` tests are each red without the carry. Restricting the `peek` carry in `cache_frame_with_format` to `SampleFormat::F32` turns exactly those two red (`4 passed; 2 failed`), and the four f32 carry tests stay green. True.
- **Drop-in for `@ocelli/core` and `@ocelli/react`.** Re-read against the base. `index.ts` adds only the type `SampleFormat`. `HandoffMeta.sampleFormat`, `BulkSink.commitAllocatedU16` and `SessionBulkExports.commit_cached_frame_u16` are optional, and `acceptTransferredFrame` maps an absent form to `f32`. `FrameMessage`'s shape is unchanged. `pool.size`, `releaseBodies` (an unstarted slot answers false, as a started empty one did) and `close` keep their answers. `OcelliStackView`'s props are unchanged, and the new key functions reproduce the base `optionKey` composition: `onlyFields` is `Reflect.ownKeys` split into names and symbols, `fieldValue` is the base's field map, the window key is `null`, `"invalid"` or the field key as before, and an undefined or non-object window or pan is `"invalid"` in both. The two observable changes, lazy start of slots 1 and up and the render worker's refusal of a decode worker from an older build, are already documented in `public-api.md`, except the `aborted` answer for a failed lazy start (N1, carried).

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `cargo test -p ocelli-cache -p ocelli-wasm --lib -j 2` | copy of tree `073b6040` | executed now | exit 0, `44 passed; 0 failed; 1 ignored` and `152 passed; 0 failed; 2 ignored` |
| vitest over `stack-render.worker`, `stack-decode.worker`, `stack-view`, `stack-workers`, `bulk`, `OcelliStackView` | copy | executed now | 6 files, `318 passed` |
| M1 to M3, one display validity comparison each replaced with `true` | copy | executed now | each `1 failed, 13 passed`, the new test failing on its matching case |
| M4, all three replaced | copy | executed now | `1 failed, 13 passed` |
| M5, the `peek` carry limited to the f32 arm | copy | executed now | the two `cache_frame_u16_keeps_*` tests FAILED, the four f32 carry tests ok |
| P1 probe `p7_probe_f32_non_multiple`: commit an f32 frame, then `commit_cached_frame` a wire of `PIXELS * 4 - 1` bytes | copy | executed now | `Err(Shape)`, and `drawn()` equals the bytes before the refused commit |
| `python3 scripts/prose_check.py --staged` (worktree `.venv`) | worktree index, read-only | executed now | `OK: voice rules clean over 35 file(s)` |
| `git diff 3e34a276 073b6040` | pass 6 tree against this tree | executed now | changes since pass 6 are the plan, three review files, `cpu.rs`, the session rustdoc and the new React test. No ledger or LLD file changed |

## Defects

### D1, `cache.md` says an f32 commit whose length is not a multiple of 4 is displayed and not cached, but it is refused `Shape` and displays nothing new

**Where**: `docs/lld/cache.md:559-560`, "A commit with no content id, or one whose f32 length is not a multiple of 4 and so holds no samples, is displayed and not cached."

**What**: `commit_current_frame` (`crates/ocelli-wasm/src/session.rs:760-766`) refuses every length other than `pixels * 4` or `pixels * 12` with `SessionError::Shape` before `remember_frame` runs, and both admitted lengths are multiples of 4. So no commit route reaches the display with a non-multiple-of-four f32 length. The sentence that follows it says the u16 case is refused `Shape`, so the paragraph now presents the two forms as behaving differently when they behave the same.

**Why it is wrong**: a false claim in prose, microscope section 3. The base already refused this length (`5b0ca350`'s `commit_current_frame` has the same `checked_mul(4)` and `checked_mul(12)` check), so the falsehood is older than F-325, but F-325 rewrote this sentence (it inserted "f32") and placed the contrasting u16 sentence beside it.

**Evidence**: probe P1. `commit_cached_frame` with `PIXELS * 4 - 1` bytes answered `Err(Shape)` and the drawn bytes were unchanged. The shipped tests `a_u16_wire_that_is_not_words_per_pixel_is_refused_and_changes_nothing` show the u16 half of the same rule.

**Scope and regression**: readers of the cache LLD. Smallest fix: delete "or one whose f32 length is not a multiple of 4 and so holds no samples" and say a commit of either form whose length is not one or three samples per pixel is refused `Shape` and caches nothing.

### D2, the plan says the decode worker's length cross-check refuses a disagreement, but it falls back to the f32 wire

**Where**: `.claude/plans/F-325-design.md:875-876`, Area E, "The two lengths are cross-checked in the decode worker (`u16Len === sampleLen / 2`), so a disagreement refuses rather than misreads."

**What**: `packages/core/src/stack-decode.worker.ts:445-450` computes `useU16 = u16Len !== 0 && sampleLen % 2 === 0 && u16Len === sampleLen / 2` and, when it is false, sends the f32 wire named `"f32"`. Nothing is refused. The code comment above it says "the f32 samples are sent instead".

**Why it is wrong**: a false claim in the design plan's u16 handoff section, microscope section 3. A reader of the plan would expect a frame to fail when the decode's two lengths disagree.

**Evidence**: the shipped test `falls back to the f32 wire when the reported u16 length is not half the f32 one` (`packages/core/src/stack-decode.worker.test.ts:818-833`) passes in this pass's run and asserts `sampleFormat` `"f32"` and the full f32 length for exactly that disagreement.

**Scope and regression**: plan readers only, the code is right. Smallest fix: "so a disagreement sends the f32 wire rather than a u16 wire of the wrong length."

## Smells

None.

## Nitpicks

### N1, the refusal a lazily started slot gives when its worker cannot be constructed is not in `public-api.md` (carried from pass 6 N2)

`docs/lld/public-api.md:748-754` is unchanged. `postStackFetch` (`packages/core/src/stack-workers.ts:734-756`) answers `{ ok: false, refusal: { code: "aborted" } }` for that failure, and a later fetch retries the slot.

### N2, AC16 does not name the new display test

`.claude/plans/F-325-design.md:584` lists four React tests for AC16 and not `forwards a display, window or pan that gains an unknown own key in place`, which is now the only guard on the display cache's validity bits.

### N3, stale line citations in the plan

For example Area E cites `sample_u16_ptr` at `remote.rs:3236`, and the function is at `:3239`. The In scope list two sections earlier has the right number.

## Verified clean

- The sentences in `cache.md`'s committed frame and residency paragraphs other than D1: the `CompactSamples` arms, the 4 bytes per sample charge for both forms plus mask and table (`image.rs:684-699`), the u16 commit and prefetch exports, F-324's carry on both prefetch forms (M5), the resident show adopting `samples_shared()` with no sample copy (`session.rs:1385-1391`), the cold u16 commit sharing one `Rc` with its entry, the f32 commit keeping its own plane beside the entry (`cache_committed_frame` copies `stored_samples()` into `new_compact`), and a u16 handle materialising one plane only when a reader asks (`stored_samples`, `session.rs:2343-2360`).
- `public-api.md`'s F-325 paragraphs: `SampleFormat` exported from `index.ts:45`, optional on `HandoffMeta`, required on the port frame message by `exactKeys` and `sampleFormatOf` (`stack-render.worker.ts:739`, `:678`), refused with `attribute`, `bulk.ts`'s `sampleFormatOf` defaulting absent to `f32`, `commitOwned` throwing `ExportUnavailable` for a u16 wire on a sink without `commitAllocatedU16`, the four wasm exports by their `js_name`, eager start for a factory or an explicit count, and warm once per pool on the first show (`stack-view.ts:1003`, `stack-workers.ts:481-486`), never for a custom factory.
- `typescript-packaging.md`'s F-325 sentences, against `OcelliStackView.tsx` and `bulk.ts`.
- `build-targets.md`'s profile lines against `Cargo.toml`, and the ceilings against `ci/wasm-size-budget.json` times 1.05. `benchmarks.md`, the README cine paragraph and the AS_BUILT figures agree with each other. The batch record itself was checked in pass 5 and not re-read.
- The AS_BUILT F-325 entry's session and cache claims: the resident show, the cold u16 commit and the u16 prefetch carry.
- The plan's Scope, Compatibility, State transitions, Ownership, Area D and Area I against the code, and every test name in AC8, AC9, AC10, AC13, AC14, AC15, AC16 and AC17 exists.
- `stack-render.worker.ts`'s `expectedWireBytes`: `readFrameFactsRecord` admits only `sampleLen === columns * rows * 4` or `* 12` (`frame-facts.ts:148-155`), so halving is exact.
- Voice: `prose_check.py --staged` clean.

## Limitations and handoff

- Not run: the ten `stack.mjs` modes, the boundary suite, `cpu-canvas.mjs`, the oracle and the wasm size check. Big-endian branches were read and not executed.
- The decode worker and the raster were reviewed only at their interface with this area. D2 is a plan sentence about the decode worker's interface.
- D1 and D2 are one-sentence prose fixes and need a fresh pass over the changed lines. N1 to N3 do not block.

## REPORT

F-325 pass 7, session, cache and packaging. 2 defects, 0 smells, 3 nitpicks. Both pass 6 fixes are correct, and the new React test goes red under each validity comparison mutation. D1: `docs/lld/cache.md:559-560` says an f32 commit whose length is not a multiple of 4 is displayed and not cached, but `commit_current_frame` refuses it with `Shape` (probe P1). D2: `.claude/plans/F-325-design.md:875-876` says the decode worker's length cross-check refuses a disagreement, but it sends the f32 wire, which a shipped test asserts.
