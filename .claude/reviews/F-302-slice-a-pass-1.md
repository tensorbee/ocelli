# F-302 review, slice A pass 1

**Reviewed**: staged tree `0c5bf69d6ad24b51bf2aa75af02a18cf4f62665d`, HEAD `0df8ccab` plus the staged change set (`git diff --cached`, nine files). No unstaged paths before or after. This report is the only file the pass wrote. Every mutation ran in a detached `git worktree` under the scratchpad with the staged patch applied, and that worktree was removed afterwards.
**Scope**: slice A, AC1 to AC4 and AC8 of `.claude/plans/F-302-design.md`. Slice B (AC5, AC6, the purge section) is not reviewed.
**Author / reviewer**: author is the Claude implementer agent named in `.claude/scratch/F-302-progress.md`. Reviewer is an independent Claude Opus 5.5 subagent that wrote none of the plan or the code.
**Result**: 1 defect, 1 smell, 3 nitpicks

## Acceptance challenged

- **AC2, other routes that could drop the displayed frame.** I added three reviewer tests to `session_cache` in the scratch worktree. (a) Release the displayed index 1, then `show_resident(1)` with the same content returns `Ok(0)`, the committed samples stay at 20.0 and no event is pushed. A re-commit with new samples (25.0) under the same key caches again (`used` 2,097,152). Scrolling away to a resident index 0 and back shows 25.0, not the stale 20.0. (b) Release the displayed index 2 (a non-flat ramp, `v % 251`), then `set_frame_budget(0)` evicts every other frame and moves the band to Low. A resize to 3 by 5 then draws bytes equal to a control session that released nothing and took the same budget change. (c) `release_frame` then `release_series(5)` returns 2 and the `Released` payload carries 2,097,152 bytes, so the series range and the charge agree after a single remove. All three passed. The accept-mask path (`session.rs:677-685`) re-inserts only when `frames.remove` finds the key, so after a release it creates no entry. Read, not executed.
- **AC3, no-op releases.** A key not held, another series, another frame of a held instance, and a repeat each return 0 and leave the ring at its 16-byte header (author tests plus reviewer test c). With the cache off (budget 0) a release returns 0 and pushes nothing. `release_frame` returns before `emit_band` on a miss (`session.rs:846-848`). A release only lowers `used`, so a crossing can only go downward, and the crossing case pushes exactly `[KIND_PRESSURE]`.
- **AC4, u64 above 2^53.** `releaseFrame` passes the validated `bigint` through untouched (`frame-cache.ts:167-173`), so the implementation is correct. The tests do not prove it, see S1.
- **Boundary test runs against the built module.** I built `wasm-pack build crates/ocelli-wasm --dev --target web` into a scratch out-dir and ran `vitest.boundary.config.ts` with `OCELLI_BOUNDARY_MODULE` pointing at it. Three export mutations, each rebuilt, turned "caches, shows, reports and releases committed frames with bigint identities" red. See Evidence.
- **AC8.** Release builds of the render, decode and volume modules are inside their ceilings. Removing `release_frame` from `VOLUME_EXPORTS` makes `pin_and_size_check.py --with-size` report "volume bindings export release_frame, which the volume module does not declare". `VOLUME_EXPORTS` is the only tuple that lists the session cache exports (`release_series` appears nowhere else), so it is the right one to grow.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `cargo test -p ocelli-wasm --lib release` with three reviewer tests | staged patch plus reviewer tests | now | 0, 10 passed, including both author tests |
| Mutation: drop `emit_band` in `release_frame` | `session.rs:849` | now | AC1/AC3 test red, AC2 test green |
| Mutation: key built with frame 0 | `session.rs:845` | now | AC1/AC3 test red |
| Mutation: clear `stored_samples` on release | `session.rs` | now | AC2 test red |
| `npx vitest run frame-cache.test.ts options.test.ts index.test.ts` | staged patch | now | 0, 21 passed |
| TS mutation: drop `refuseUnknownOptions` | `frame-cache.ts:168` | now | red |
| TS mutation: frame not validated | `frame-cache.ts:171` | now | red |
| TS mutation: series wrapped by `BigInt.asUintN(64, ...)` | `frame-cache.ts:169` | now | red |
| TS mutation: instance and frame swapped at the export call | `frame-cache.ts:172` | now | red |
| TS mutation: `BigInt(Number(series))` at the export call | `frame-cache.ts:172` | now | **green**, 11 passed. S1 |
| Same mutation with `FRAME_KEY.series` at `0x20_0000_0000_0001n` | scratch test edit | now | red |
| Boundary suite, dev build into scratch | staged patch | now | 24 of 27 pass. The 3 failures are the `pkg-volume` describe, whose module the header's build does not produce. The F-302 test passes |
| Boundary mutation: export masks series to the low 32 bits | `session.rs:2174` | now, rebuilt | red, "expected false to be true" |
| Boundary mutation: export always returns 1 | `session.rs:2174` | now, rebuilt | red, "expected true to be false" |
| Boundary mutation: no `emit_band` | `session.rs:849` | now, rebuilt | red, "expected [] to deeply equal [ 'cache.pressure' ]" |
| `bin/ocelli.sh wasm`, `wasm-decode`, `wasm-volume`, then `pin_and_size_check.py --with-size` | staged patch, release profile | now | render 2,260,520 of ceiling 2,317,649, decode 2,543,795 of 2,551,302, decode gzip 1,091,959 of 1,092,972, volume 3,501,598 of 4,583,005. Exit 1 only because the video and mpeg2 packs were not built in the scratch tree |
| Mutation: `release_frame` removed from `VOLUME_EXPORTS` | `pin_and_size_check.py:995` | now | the volume bindings line fires |
| `gate guards`, clippy, fmt, typecheck | | prior receipt, the author's | not rerun |

## Defects

### D1, the options LLD now says `StackFrameKey` is not checked

**Where**: `docs/lld/public-api.md:154`, "Records such as `HandoffMeta`, `StackFrameKey` and `PackedCommand` are not checked." The table at `:140-152` has no `StackFrameKey` row.
**Trigger**: `releaseFrame(wasm, { series: 5n, instance: 1, frame: 0, index: 1 })`.
**Expected and actual**: the LLD says the record is not checked, so the extra key would be accepted. The diff registers `StackFrameKey` in `OPTION_KEY_LISTS` (`options.ts:295`) and `releaseFrame` throws `UnknownOption` (asserted in `frame-cache.test.ts`). `writeStack` still does not check it (`bulk.ts:150`), so the true statement is that one entry point refuses and the other does not.
**Contract**: microscope section 3, a false claim in prose. `docs/lld/public-api.md` is the as-built record of the options rule.
**Smallest fix**: add a `StackFrameKey | releaseFrame` row, remove `StackFrameKey` from the "not checked" sentence or say `writeStack` does not check it. The "eleven names" at `:138` was already stale before this diff (`OPTION_KEY_LISTS` now holds 15). It is worth correcting in the same edit, but it is not counted here.

## Smells

### S1, no fixture key above 2^53, so a Number round trip of the series passes

**Where**: `packages/core/src/frame-cache.test.ts:84`, `FRAME_KEY.series` is `0x1_0000_0005n`, and the boundary step uses the same `0x1_0000_0005n` (`boundary.wasm.test.ts:1108`).
**Trigger**: replace the export call with `wasm.release_frame(BigInt(Number(series)), instance, frame)`.
**Expected and actual**: the AC4 suite should go red, because the plan's rejected implementation is "a truncated number reaching wasm". It stays green, 11 of 11, because 4,294,967,301 is exact in an f64. With the fixture at `0x20_0000_0000_0001n` and the expected call strings updated, the same mutation goes red.
**Failure mechanism**: slice B posts the key to the render worker in a message (plan, "posts one message to its render worker"). A key flattened through a JSON or number field there would collide two series that differ only below the f64 mantissa, and the release would hit the wrong series or none. The u32 truncation the current fixture catches is the less likely bug.
**Contract**: microscope section 2. The brief asks for u64 handling above 2^53.
**Smallest regression**: set `FRAME_KEY.series` to `0x20_0000_0000_0001n` and the expected strings to `9007199254740993`.

## Nitpicks

- **N1.** `StackFrameKey` now has two policies. `writeStack` accepts a key with extra fields and `releaseFrame` refuses the same object with `UnknownOption`. TypeScript's excess-property check only fires on literals, so an app that keeps richer key records can pass them to `writeStack` and then fail at `releaseFrame`. The plan asked for the list, so this is not blocking. D1's doc row should state it.
- **N2.** AC4's refusal list tests `instance: 1.5` only. `instance: -1` and `instance: 2 ** 32` go through the same `u32` helper as `frame`, so the risk is low. A non-object key (`null`) giving `InvalidOptions` is not tested for `releaseFrame`.
- **N3, pre-existing.** The `boundary.wasm.test.ts` header gives one build command, but the "volume remote staging built boundary" describe loads `crates/ocelli-wasm/pkg-volume` and fails without it. This is not part of this diff. The F-302 steps do not depend on it.

## Verified clean

- `Session::release_frame` uses `ImageCache::remove`, which emits no event, and the session adds only `emit_band`. No `Released` event, no counter change, so the next pressure reading's eviction counts are not inflated.
- The export sits beside `release_series` under the same cfg, uses `with_session(...).unwrap_or(0)`, and wasm-bindgen maps `u64` to `bigint`. The size gate confirms it reaches the volume pack.
- `STACK_FRAME_KEY_KEYS` follows the `RESIDENT_FRAME_REQUEST_KEYS` pattern exactly: `as const satisfies`, a `Missing*` exclusion, a `*Complete` constant joined into `OPTION_LISTS_COMPLETE`, and an `OPTION_KEY_LISTS` entry. Seeding `StackFrameKey` in `optionTypeNames` follows the precedent of `RenderedSecondaryCapture`, which also lacks the `Options` or `Request` suffix. `index.ts` and `index.test.ts` add the one name.
- Every refusal case asserts `wasm.calls` is empty, so no export is called on refusal.
- README, `use.html` and `more.html`: none mentions `releaseFrame`. `more.html:1630` names `releaseSeries` only as an example and does not claim the list is complete, so nothing there went stale.
- No `as` cast, no `unsafe`, no pixel arithmetic in the diff. No em-dash or prose semicolon in the new comments.

## Limitations and handoff

- `gate --floor`, `gate guards`, clippy and fmt were not rerun. They are the author's receipts.
- The video and mpeg2 packs were not built, so `pin_and_size_check.py --with-size` exited 1 on their absence only. Every other line it printed was clean.
- No browser or worker observation. The boundary suite runs the module in Node.
