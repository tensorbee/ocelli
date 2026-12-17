# F-325 review, pass 5, session, cache and packaging

**Reviewed**: `git diff --cached 5b0ca350` on branch `story/F-325` in `/data/projects/ocelli-wt/f325`. HEAD is the WIP commit `2326a56a`. The index tree is `03091e53a5cba67945ac88660ffe756f18697612` (`git write-tree`, the same at the start and at the end of the pass, no `index.lock`). `git status` shows every changed path staged. Probes and mutations ran in the copy `/tmp/claude-1000/s/417646698672/scratchpad/p5-session` (git link removed, `node_modules` linked to the canonical checkout, Node 24.23.0) with `CARGO_TARGET_DIR=/data/projects/ocelli/target/p3-session` and `-j 2`. The copy was deleted afterwards. The worktree was not modified.

**Author / reviewer**: The F-325 implementer wrote the tree and the pass 1 to 4 remediations. This reviewer is an independent agent that wrote none of it and did not write passes 1 to 4.

**Result**: 1 defect, 0 smells, 3 nitpicks.

## Acceptance challenged

- **Pass 4 D1, `writeFrame` on a ticketed sink.** `packages/core/src/bulk.ts:350-358` now runs the `sampleFormat` refusal only when `session.commitAllocated === undefined`, so a ticketed sink reaches `refuseUnknownOptions` at `:364` and answers `UnknownOption` with `option` `sampleFormat`, the base's answer and `public-api.md:168`'s contract. The new test `refuses a sampleFormat key on a ticketed sink as an unknown option` (`bulk.test.ts:244-278`) asserts the code, the option and zero allocations. Mutation: dropping the `commitAllocated === undefined &&` guard turns exactly that test red (`1 failed | 57 passed`). The doc above `writeFrame` (`bulk.ts:336-342`) states both branches. Closed.
- **Pass 4 D2, Use book named.** `docs/sprints/AS_BUILT.md:9659-9664` and `.claude/plans/F-325-design.md:1465-1468` both name the `auto_window` sentence at `examples/folder-viewer/src/use.html:797`, and `git diff --cached 5b0ca350 -- examples/folder-viewer/src/use.html` shows that one paragraph only. Closed.
- **Pass 4 D3, doc comment placement.** The handle test (`session.rs:10074-10091`) now carries only its own two doc lines, and the draw test's full rationale sits directly above `the_cold_u16_commit_draws_every_f32_commit_byte` (`:10093-10120`). Closed.
- **Pass 4 N1 to N3.** The plan's scope list (`F-325-design.md:418-423`) names `commitAllocatedU16` as the sink method, `commit_cached_frame_u16` as the wasm exports member and the port message's field as required. `public-api.md:699-701` says the field is required on the render worker's internal port frame message and not on the exported `FrameMessage`. `mirror_wire_bytes`' doc (`session.rs:2761-2769`) names both callers, and `remember_u16_frame`'s doc (`:1769-1771`) says "the caller's shape check", which is right because its direct caller `commit_current_frame` holds the `wire_shape` check (`:762-766`). Closed.
- **Drop-in replacement, again.** `index.ts` only adds `SampleFormat`. `HandoffMeta.sampleFormat`, `BulkSink.commitAllocatedU16` and `SessionBulkExports.commit_cached_frame_u16` are optional. `writeFrame` with a ticketed sink, the stock route, now answers as the base does. `acceptTransferredFrame` defaults an absent form to `f32`. `releaseBodies` over a lazy slot counts it as holding no body, which is true because it never received a fetch. `close`, `disconnect`, `postRelease` and `replaceTrapped` tolerate a null worker. The render worker always gives a u16 commit the stack index, epoch and content (`stack-render.worker.ts:802-810`), so `commitAllocatedU16`'s "only to a cached stack frame" refusal is unreachable from the stock route. `OcelliStackView`'s props and exports are unchanged.
- **One fresh mutation in the session.** Removing the `stash_plane` call from `remember_u16_frame` (`session.rs:1778`) turns `a_u16_commit_clears_the_stale_plane_a_reader_would_answer` and `a_u16_commit_after_an_rgb_draw_never_draws_the_stale_plane` red (`150 passed; 2 failed`), so the stale-plane guard is executed and discriminating.
- **`compact_word` by hand.** `0.5`, `65535.5`, `-0.0`, a subnormal, `-1`, `65536`, `2^24`, NaN and both infinities each fail either the bias round trip or `u16::try_from` of the bit difference, and every `u16` survives both, which is what the tests at `image.rs:1431-1470` assert.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `cargo test -p ocelli-cache --lib -j 2` | copy of tree `03091e53` | executed now | `44 passed; 0 failed; 1 ignored` |
| `cargo test -p ocelli-wasm --lib -j 2` | copy | executed now | `152 passed; 0 failed; 2 ignored` |
| vitest over `stack-render.worker`, `stack-view`, `stack-workers`, `bulk`, `OcelliStackView` | copy | executed now | 5 files, `286 passed`, one more than pass 4, the new ticketed-sink test |
| M1 `writeFrame` stand-in guard applied to every sink | copy | executed now | exactly `refuses a sampleFormat key on a ticketed sink as an unknown option` FAILED |
| M2 `remember_u16_frame` without `stash_plane` | copy | executed now | the two stale-plane tests FAILED |
| `git diff --cached 5b0ca350 --stat` crate census | index | executed now | touches `ocelli-core` and `ocelli-dicom` besides the AS_BUILT list. See D1 |
| README and `benchmarks.md` batch numbers against `/data/projects/ocelli/.claude/scratch/F-322-progress.md` section "2026-12-16 13:46" | record | read now | every CPU ms, RSS, p95, step, next-image and final-b figure matches |
| `ci/wasm-size-budget.json` | tree | read now | 2,207,285 times 1.05 is 2,317,649, the ceiling `build-targets.md:679` names |

## Defects

### D1, AS_BUILT's crate list omits `ocelli-core` and `ocelli-dicom`, both changed by the diff

**Where**: `docs/sprints/AS_BUILT.md:9634-9635`, "**Crates / packages modified.** ocelli-render, ocelli-pixel, ocelli-cache, ocelli-viewport, ocelli-wasm, @ocelli/core, @ocelli/react and tools/bench."

**What**: the staged diff changes `crates/ocelli-core/Cargo.toml` (adds `bytemuck`) and `crates/ocelli-core/src/value.rs` (`#[repr(transparent)]`, `bytemuck::NoUninit` and the new public `Stored::as_le_bytes`), and `crates/ocelli-dicom/src/lib.rs` (a new public re-export `pub use dicom_core::PrimitiveValue`). Neither crate is in the list. `as_le_bytes` is the function `Session::last_frame`, `remember_frame`, `remember_u16_frame` and `show_resident` gate on (`session.rs:313`, `:1399`, `:1733`, `:1779`), so it sits in this area's own code path. The plan itself names both crates (`F-325-design.md:924-925` and `:1208`).

**Why it is wrong**: a ledger claim that is false against the tree, the microscope's section 3. AS_BUILT is where a later reader looks to learn which crates' public surface a story moved, and both omissions are public API additions: a new method on `ocelli-core`'s `Stored`, the type every pixel path uses, and a new re-export from `ocelli-dicom`.

**Evidence**: `git diff --cached 5b0ca350 --stat -- crates/ocelli-core crates/ocelli-dicom` prints `crates/ocelli-core/Cargo.toml | 2`, `crates/ocelli-core/src/value.rs | 19` and `crates/ocelli-dicom/src/lib.rs | 4`.

**Scope and regression**: prose only. Add `ocelli-core` and `ocelli-dicom` to the list. No test.

## Smells

None.

## Nitpicks

### N1, The stand-in `writeFrame` refusal reads `sampleFormat` with `in`, so it refuses an explicit `undefined` and an inherited key

`bulk.ts:350-358` throws `InvalidValue` when `"sampleFormat" in meta` and the value is not `"f32"`. So `{ ...meta, sampleFormat: undefined }` is refused on a stand-in sink, where `acceptTransferredFrame` defaults the same value to `f32` (`sampleFormatOf`, `bulk.ts:697-703`), and an inherited `sampleFormat` is refused although `public-api.md:172-173` says an inherited key is not checked and a declared `undefined` is accepted. The doc above `writeFrame` says "a `sampleFormat` other than `"f32"`", which literally includes `undefined`, so no sentence is false. Only a stand-in sink without `commitAllocated` is affected, and the refusal is before the allocation.

### N2, Two session doc sentences no longer describe the u16 arm exactly

`session.rs:1762-1764` says the materialized plane is not charged "because a cache entry's `bytes()` is its sample count". `bytes()` is the sample count times 4 plus the mask and table holdings (`image.rs:684-699`). `cache_committed_frame`'s doc (`session.rs:907-909`) still says "The samples exist only when the committed length was a multiple of four", which is the f32 arm's rule, while the u16 arm's words exist whenever the length is whole words, and the next paragraph of the same doc describes that arm. Neither changes what a reader would do with the function.

### N3, Plan line references drift by a few lines (carried from pass 3 N2)

`.claude/plans/F-325-design.md:446` cites `bulk.ts:483-485` for the `ExportUnavailable` refusal, which is at `:500-501` (and `:674-678` for a sink without the method). `:788-789` cite `take_plane` `:2789` and `stash_plane` `:2799`, now `:2798` and `:2808`. `:785` cites `show_resident` at `:1357`, now `:1359`. `:812-813` cite `:5212` and `:5151`, now `:5221` and `:5160`. Each still lands near the item it names.

## Verified clean

- Every pass 4 finding, D1 to D3 and N1 to N3, closed as described under Acceptance.
- `bulk.ts` u16 route: `commitOwned` refuses a u16 wire with `ExportUnavailable` on a sink without `commitAllocatedU16` before any commit, `commitAllocatedU16` checks the ticket, refuses a non-stack target and a missing export, and clears the ticket after the call. `acceptTransferredFrame` checks the form and odd lengths before allocation.
- `stack-render.worker.ts`: `sampleFormat` required by `exactKeys`, `sampleFormatOf` refuses any other value with `attribute`, `expectedWireBytes` halves only the facts record's admitted `columns * rows * 4` or `* 12` (`frame-facts.ts:148-155`), the message-level form overrides any `meta.sampleFormat` through the spread at `:802`, and the prefetch routes `cache_frame_u16` only for a named u16 wire.
- `stack-workers.ts`: lazy start ordering (`listen`, then the `connect` per live link, then `slot.worker`) so the listener's `slot.worker !== worker` check never drops a reply, a failed start terminates the worker and resolves `aborted`, and the placeholder port given to an inactive slot is replaced through the existing `slot` field of `connect`. `warmStackDecoder` posts once, only for the stock factory, and only to slot 0.
- `session.rs`: `wire_shape` products in `u64` before narrowing, `u16_words` refuses a remainder, `cache_frame_with_format` checks shape then budget, the u16 arm wraps a fresh `Rc` and keeps F-324's carry, `cache_committed_frame` shares the commit's handle, and the f32 arm copies. The plane state machine (`take_plane`, `stash_plane`, `take_stored_samples`, `restore_stored_samples`) clears every stashed plane before it can be read. `stored_samples()` is bit exact for both handle forms and `last_frame()` is a reinterpreting view on little-endian.
- `image.rs`: `new_u16` takes the caller's handle, `samples_shared` is a reference-count bump, and the charge is `sample_count * 4` plus mask and table for both forms, matching `cache.md` and the `stack.mjs:1482` and `:1731` 16,384-byte comments it cites.
- Docs: `cache.md`, `public-api.md`, `typescript-packaging.md`, `build-targets.md` (opt-level lines match `Cargo.toml:249-253`, ceilings match the budget record), `benchmarks.md` and the README cine paragraph agree with the tree and the batch record. `--matched` is DPR 1 and its absence DPR 2 (`tools/bench/src/stack_trial.mjs:492`), and `7b891e61` is a real commit, "Experiment, keep the rows a failed cine check judged".
- Ledgers: BACKLOG, CURRENT_SPRINT, SPRINT_PLAN (4 stories, 3 + 1 + 1 + 2 = 7 engineer-weeks), SPRINT_TRACKER and `allocation.json` rows agree, and AS_BUILT's LLD list names exactly the nine LLD files the diff touches.

## Limitations and handoff

- Not run: the ten `stack.mjs` modes, the boundary suite, `cpu-canvas.mjs`, the oracle and the wasm size check. The `build-targets.md` byte counts and the batch numbers were checked against their records, not re-measured.
- The big-endian branches are reviewed by reading only. No big-endian host was available.
- The decode worker's choice of form and the raster's `MonoSource::Compact` arithmetic belong to the decode and raster areas and were not re-reviewed here beyond their interface with this area.
- D1 needs a one-line AS_BUILT edit and a fresh pass over that line.

## REPORT

F-325 pass 5, session, cache and packaging. 1 defect, 0 smells, 3 nitpicks. Every pass 4 fix is correct and the ticketed-sink `writeFrame` test goes red under the mutation that reintroduces pass 4 D1. D1: AS_BUILT's "Crates / packages modified" omits `ocelli-core` (`Stored::as_le_bytes`, `bytemuck`) and `ocelli-dicom` (`PrimitiveValue` re-export), both changed by the staged diff.
