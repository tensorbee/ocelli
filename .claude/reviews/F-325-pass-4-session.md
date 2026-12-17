# F-325 review, pass 4, session, cache and packaging

**Reviewed**: `git diff --cached 5b0ca350` on branch `story/F-325` in `/data/projects/ocelli-wt/f325`. HEAD is the WIP commit `2326a56a`. The index tree is `0660685bfebba133985ed79284487b2df0e6a971` (`git write-tree`, no `index.lock` present), the same at the start and at the end of the pass. `git status` shows every changed path staged and no unstaged tracked change. Probes and mutations ran in the copy `/tmp/claude-1000/s/417646698672/scratchpad/p4-session` (git link removed, `node_modules` linked to the canonical checkout) with `CARGO_TARGET_DIR=/data/projects/ocelli/target/p3-session` and `-j 2`. The copy was deleted afterwards. The worktree was not modified.

**Author / reviewer**: The F-325 implementer wrote the tree and the pass 1 to 3 remediations. This reviewer is an independent agent that wrote none of it. The probes below are not part of the tree.

**Result**: 3 defects, 0 smells, 3 nitpicks.

## Acceptance challenged

- **Pass 3 S1, the shared handle.** `the_cold_u16_commit_shares_one_handle_with_its_cache_entry` (`crates/ocelli-wasm/src/session.rs:10103`) passes unmutated. With the pass 3 mutation, the cold commit's entry built from `Rc::new((*words).clone())` at `session.rs:928`, it is exactly the one failure (`151 passed; 1 failed`). Closed.
- **Pass 3 S2, the big-endian mirror.** Read, not executed. `remember_u16_frame` (`session.rs:1772-1785`) now calls `mirror_wire_bytes(&mut self.last_frame, self.displayed.as_ref())` after `displayed` is set to the u16 handle, when `Stored::as_le_bytes(&[])` is `None`, which is exactly a big-endian host (`crates/ocelli-core/src/value.rs:26-31`). The U16 arm of `mirror_wire_bytes` (`session.rs:2782-2787`) writes `f32::from(word).to_le_bytes()` per word, 4 bytes per sample, which is the f32 wire for the same exact value. `last_frame()` then materializes the plane, gets `None` from `as_le_bytes` and returns that mirror. The only writers of `last_frame` (`:711`, `:1398-1400`, `:1720-1734`, `:1780-1782`) leave it matching the displayed frame on every route. So the doc above `remember_u16_frame` ("`last_frame` is four bytes per sample on every host") and the `last_frame` doc (`:298-300`) are true, and `mirror_wire_bytes` is the right call because it is the same writer the resident show uses. Closed.
- **Pass 3 D1, `cache.md`.** `docs/lld/cache.md` now says a resident show and a cold u16 commit share the entry's handle, and an f32 commit keeps its own 4-byte-per-sample plane outside the budget. That matches `cache_committed_frame` (`session.rs:927-933`), where only the `Some(words)` arm shares and the f32 arm copies `stored_samples().to_vec()`. Closed.
- **Pass 3 N1 and N3.** `public-api.md` now names `commitAllocatedU16` as the sink method backed by `commit_cached_frame_u16`, and `typescript-packaging.md` scopes the same-build claim to the stock pool. The plan's state table row for `cache_frame_u16` (`.claude/plans/F-325-design.md:518`) now says the entry wraps the bulk slot's words in a fresh `Rc`, matching `session.rs:668-669`. Closed.
- **AC26, the F-323 and F-324 proofs, re-run once.** Carry disabled: 8 FAILED. Carry gated to the f32 arm: exactly the two `cache_frame_u16_keeps_the_resident_frames_*` tests FAILED. `keep_voi_lut` without its `adopted_payload` filter: the two `keep_voi_lut_refuses_*` tests FAILED. `keep_voi_lut` without `is_resident`: 4 FAILED. Mask accept without `is_resident`: 3 FAILED. Every count is pass 3's.
- **AC16, the React key cache, independently.** I extracted the base `optionKey` composition from `5b0ca350` and the new `stackValueKey` and `displayValueKey` into one module with esbuild and fuzzed 200,000 rounds of random entries and displays (holes, extra own keys, symbol keys, non-enumerable keys, an own `__proto__`, `-0`, `NaN`, nested objects), each keyed once and again after an in-place mutation so the cache path is exercised. 0 mismatches. The same fuzz against a copy whose stack cache ignores the validity bit gives 27,427 mismatches, so it discriminates.
- **Drop-in for an `@ocelli/core` and `@ocelli/react` consumer.** `packages/core/src/index.ts` gains `SampleFormat` and loses nothing. `HandoffMeta.sampleFormat`, `BulkSink.commitAllocatedU16` and `SessionBulkExports.commit_cached_frame_u16` are optional additions. No exported function changes its signature. `warmStackDecoder` is not exported from the index. `OcelliStackView` drops only the type-only imports `StackPoint` and `StackWindow`, and its props and the react index are unchanged. One behaviour change on an exported function contradicts `public-api.md`: see D1.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `cargo test -p ocelli-cache --lib -j 2` | copy of tree `0660685b` | executed now | `44 passed; 0 failed; 1 ignored` |
| `cargo test -p ocelli-wasm --lib -j 2` | copy | executed now | `152 passed; 0 failed; 2 ignored` |
| vitest over `stack-render.worker`, `stack-view`, `stack-workers`, `bulk`, `OcelliStackView` (Node 24.23.0) | copy | executed now | 5 files, `285 passed` |
| M11 cold u16 entry from a copy of the words | copy | executed now | exactly `the_cold_u16_commit_shares_one_handle_with_its_cache_entry` FAILED |
| M2 F-324 carry disabled | copy | executed now | 8 FAILED |
| M2b carry on the f32 arm only | copy | executed now | exactly the two `cache_frame_u16_keeps_*` FAILED |
| M3 `keep_voi_lut` filter removed | copy | executed now | the two `keep_voi_lut_refuses_*` FAILED |
| M4b `keep_voi_lut` residency removed | copy | executed now | 4 FAILED |
| M4 mask accept residency removed | copy | executed now | 3 FAILED |
| React key fuzz, 200,000 rounds, base against new | copy, esbuild bundle of both | executed now | 0 mismatches. 27,427 with the validity bit ignored |
| Probe: `writeFrame` into a ticketed stand-in sink, meta `sampleFormat` `"u16"`, `"f32"`, `undefined` | copy, temporary vitest, deleted | executed now on the tree and on `5b0ca350`'s `bulk.ts` | tree: `InvalidOptions` "writeFrame commits f32 samples only" for `"u16"` and `undefined`, `UnknownOption` option `sampleFormat` for `"f32"`. Base: `UnknownOption` for all three. See D1 |
| `git diff --cached 5b0ca350 -- examples/folder-viewer/src/use.html` | index | executed now | one changed line, `use.html:797`. See D2 |

## Defects

### D1, `writeFrame` with a ticketed sink now refuses a `sampleFormat` key with `InvalidOptions`, and `public-api.md` still says an unnamed key throws `UnknownOption`

**Where**: `packages/core/src/bulk.ts:347-354` (the new check, which runs before the ticketed branch's `refuseUnknownOptions`), against `docs/lld/public-api.md:168-170`, "An own key from `Reflect.ownKeys`, string or symbol, that the list does not name throws `OcelliError` code `UnknownOption`", and the table row at `:151` that names `writeFrame` with a ticketed sink as a checker of `FrameCommitMeta`.

**What**: `sampleFormat` is not in `FRAME_COMMIT_META_KEYS`. On the base, `writeFrame(wasm, sink, bytes, { ...validMeta, sampleFormat: "u16" })` with a sink that has `commitAllocated`, which includes the stock `sessionBulkSink`, threw `UnknownOption` with `error.option === "sampleFormat"`. On the tree it throws `InvalidOptions` with no `option`, and so does `sampleFormat: undefined`. Only `sampleFormat: "f32"` still reaches the unknown-key refusal. Both versions refuse before allocation, so no pixel changes. The refusal code and `error.option` do.

**Why it is wrong**: `public-api.md`'s "What is refused" paragraph is the contract a caller matches on, and it is now false for this key on the ticketed route. The pass 3 decode D1 remediation moved the check above the ticketed branch to cover stand-in sinks, and that change of order also changed the ticketed sink's answer. It is the one place where F-325 is not a drop-in replacement for an `@ocelli/core` caller, and the new `public-api.md` F-325 paragraph does not mention it.

**Evidence**: the probe above, run against the tree's `bulk.ts` and then against `5b0ca350`'s `bulk.ts` in the same copy. Tree: `code=InvalidOptions option=undefined message=writeFrame commits f32 samples only allocs=0` for `"u16"` and `undefined`, and `code=UnknownOption option=sampleFormat` for `"f32"`. Base: `code=UnknownOption option=sampleFormat message=FrameCommitMeta has no option "sampleFormat" allocs=0`.

**Scope and regression**: any caller of the exported `writeFrame` that matches `UnknownOption` or reads `error.option`. Smallest fix: run the `sampleFormat` refusal only in the stand-in branch (when `commitAllocated` is undefined), so the ticketed sink keeps `UnknownOption` and the stand-in sink is still covered. Then update the `writeFrame` doc at `bulk.ts:336-339` to match, and add a bulk test that the ticketed sink answers `UnknownOption` with `option` `sampleFormat` for `"u16"`. The other fix is to keep the code and state the exception in `public-api.md:168`, which leaves the consumer-visible change.

### D2, AS_BUILT and the plan say the Use book is unchanged, and the tree changes `use.html:797`

**Where**: `docs/sprints/AS_BUILT.md:9660-9661`, "The Use book and the More page are unchanged because their CPU and tier sentences are still true." `.claude/plans/F-325-design.md:1462`, "So the only user-facing change is the README's fps sentence". The changed line is `examples/folder-viewer/src/use.html:797`.

**What**: the pass 2 decode N3 remediation rewrote the `auto_window` sentence in the Use book ("returns the window a pool of one image would, through a histogram of the stored values when the frame admits one and the pool otherwise"). Neither ledger was updated, so both now claim a user-facing document is unchanged when the staged diff changes it.

**Why it is wrong**: the microscope's claims rule, and the user-docs rule that every story's record of README, Use book and More page is checkable. A reader auditing user-facing changes from AS_BUILT would miss the Use book edit.

**Evidence**: `git diff --cached 5b0ca350 -- examples/folder-viewer/src/use.html` shows one replaced paragraph at `:797`.

**Scope and regression**: prose only. Name the `use.html:797` `auto_window` sentence in AS_BUILT's user-facing line and in the plan's user-facing documentation section beside the README sentence. No test.

### D3, The new handle test was inserted inside the draw test's doc comment, so the draw test's rationale now documents the handle test

**Where**: `crates/ocelli-wasm/src/session.rs:10074-10103`. The doc block that begins "The cold u16 commit draws every byte the f32 commit draws" (`:10074`) and explains the discriminating shapes, the 640 by 640 device and the reference blend kernel runs straight into the new test's own two lines (`:10100-10101`) with no item between them, so all of it attaches to `the_cold_u16_commit_shares_one_handle_with_its_cache_entry` (`:10103`). `the_cold_u16_commit_draws_every_f32_commit_byte` (`:10120`) now has no doc at all. On the base WIP commit `2326a56a` the same block sat directly above the draw test.

**What**: the handle test's documentation now says it compares drawn bytes over four shapes and pins two VOI shapes against the reference kernel, none of which it does. The draw test, whose whole value is that its shapes are discriminating, loses the explanation of why they are.

**Why it is wrong**: a false claim in prose about the item it documents, and the microscope's "would this test fail" check depends on that rationale sitting beside the test it justifies.

**Evidence**: `git show 2326a56a:crates/ocelli-wasm/src/session.rs` has `/// defect in it.` then `#[test]` then `fn the_cold_u16_commit_draws_every_f32_commit_byte`. The staged tree has `/// defect in it.` then the two handle-test lines, then `#[test]` and the handle test.

**Scope and regression**: test documentation only. Move the new test (with its two doc lines) above `:10074` or below the draw test. No behaviour change.

## Smells

None.

## Nitpicks

### N1, The plan's scope list still calls the frame message's `sampleFormat` optional

`.claude/plans/F-325-design.md:421`, "The optional `sampleFormat` field on the worker frame message (`stack-render.worker.ts:39-41`)". The render worker requires it (`exactKeys` required list and `sampleFormatOf`, `stack-render.worker.ts:739` and `:678-681`), and the plan's own Compatibility list (`:450-452`) says so. `:419-420` also still calls `commit_cached_frame_u16` a "sink method" at `bulk.ts:162`, which is the `SessionBulkExports` member. The sink method is `commitAllocatedU16`. This is pass 3 N1's wording, now fixed in `public-api.md` but not in the plan.

### N2, "the section 24 frame message" in `public-api.md` is the name the exported `FrameMessage` carries

`docs/lld/public-api.md:699-700` says the field is "required on the section 24 frame message". `bulk.ts:74` documents the exported `FrameMessage` as "Section 24's decode-to-render message", and that type has no `sampleFormat` field. The form rides in its optional `meta.sampleFormat`, and `acceptTransferredFrame` defaults it. The sentence means the render worker's internal port message. Naming it that way would remove the ambiguity.

### N3, `mirror_wire_bytes`' doc still describes it as the resident show's writer only

`session.rs:2761-2769` says the function "is the big-endian mirror's only writer on a resident show" and that it is a free function "so a resident show can call it". Since pass 3 it is also the u16 commit's big-endian writer (`:1780`). Still true as worded, but it no longer names both callers. Separately, `remember_u16_frame`'s doc (`:1770-1771`) says the `Length` refusal is made unreachable by "the shape check above", which lives in the caller `commit_selected_frame_with_format`, not above in this function.

## Verified clean

- Every pass 3 finding: D1, S1, S2, N1 and N3 closed as described under Acceptance. N2 (line drift) was not rechecked.
- The plane state machine is unchanged since pass 3 apart from the big-endian arm: `remember_u16_frame` sets `displayed`, stashes the plane, then mirrors or clears `last_frame`, and the stash clears the plane before it can be read.
- `cache_frame_with_format` (`session.rs:616-689`): shape check in both forms before the budget check, the u16 arm wraps a fresh `Rc`, and F-324's `peek` carry runs for both arms.
- `CommittedFrame::new_u16` and `samples_shared` (`crates/ocelli-cache/src/image.rs:641-664`): the entry takes the caller's handle, and the charge is `sample_count * 4` plus mask and table for both forms (`:684-699`).
- `stack-workers.ts`: `eager` is exactly a supplied factory or an explicit count, slot 0 always starts at open, the lazy start in `postStackFetch` reconnects every live link through the existing `slot` replacement in `onConnect` (`stack-render.worker.ts:1182-1217`, unchanged from the base), and a failed lazy start resolves `aborted` and terminates the started worker. `postRelease`, `disconnect`, `terminate` and `replaceTrapped` all tolerate a null worker. `warmStackDecoder` posts once per stock pool and never for a custom factory, as `public-api.md:747-753` says.
- `stack-render.worker.ts`: the required `sampleFormat`, `expectedWireBytes` halving only the admitted f32 lengths, and the `cache_frame_u16` route.
- The wasm exports `public-api.md` names exist: `session.rs:3097`, `:3182`, `remote.rs:3239`, `:3247`.
- `typescript-packaging.md`'s description of the React key cache matches the fuzz result.
- The ledger rows for F-325 in BACKLOG, SPRINT_PLAN, CURRENT_SPRINT, SPRINT_TRACKER and `allocation.json` agree with each other. `build-targets.md`'s `opt-level` entries match `Cargo.toml:247-253`.

## Limitations and handoff

- Not run: the ten `stack.mjs` modes, the boundary suite, `cpu-canvas.mjs`, the oracle and the wasm size check. The `build-targets.md` byte counts and the README and `benchmarks.md` batch numbers were not re-measured. Pass 3 checked the numbers against the record.
- The big-endian branch is reviewed by reading only. No big-endian host was available.
- D1 sits in `bulk.ts`, which the decode area also reviews. It is reported here because it is the one consumer-visible departure from a drop-in replacement and the contract it breaks is in `public-api.md`.
- The copy and its probes were deleted after the pass. The target directory was left in place.

## REPORT

F-325 pass 4, session, cache and packaging. 3 defects, 0 smells, 3 nitpicks. Every pass 3 fix is correct: the new handle test goes red under the Rc-clone mutation, the big-endian `remember_u16_frame` arm is right by reading, and the F-323 and F-324 proofs give pass 3's counts. D1: `writeFrame` on a ticketed sink now refuses `sampleFormat: "u16"` with `InvalidOptions` where the base and `public-api.md:168` give `UnknownOption`. D2: AS_BUILT and the plan say the Use book is unchanged, and `use.html:797` changed. D3: the new handle test sits inside the draw test's doc comment.
