# F-325 review, pass 9, decode area

**Reviewed**: the staged tree `339e36722679a955c6c634ec20dadfc1c61b0689` (`git write-tree` in `/data/projects/ocelli-wt/f325`, at the start and the end of the pass), read as `git diff --cached 5b0ca350`, restricted to the decode area: `crates/ocelli-pixel`, `crates/ocelli-wasm/src/remote.rs`, `packages/core/src/{stack-decode.worker,bulk}.ts` and their tests, `compact_word` in `crates/ocelli-cache/src/image.rs`, `docs/lld/pixel-pipeline.md`, `examples/folder-viewer/src/use.html`, plan Areas D, E, F and G, the consumer map and the ACs that name decode tests. The change since pass 8 (`git diff 7aa50b13 339e3672`) touches, in this area, the plan (Area F and two citations), the `auto_window` rustdoc, the `identity_wire` rustdoc and `bulk.test.ts`. No unstaged tracked change.

**Author / reviewer**: the author is the F-325 implementer. This pass is an independent reviewer subagent with no part in the implementation or its remediations. No subagents were spawned. Probes and mutations ran only in a copy at `/tmp/claude-1000/s/417646698672/scratchpad/p9-decode` (sources touched after rsync, `CARGO_TARGET_DIR=/data/projects/ocelli/target/p3-decode`, `-j 2`, `node_modules` symlinked) and a standalone probe in `p9-fmt`, both deleted at the end. The worktree was not modified.

**Result**: 0 defects, 0 smells, 2 nitpicks.

## Acceptance challenged

- **Pass 8 D4, AC15's "before any allocation", by mutation.** `u16Mock` now counts every `alloc` and `bulk_ticket` call (`bulk.test.ts:1624-1631`), and the odd-length and foreign-form tests assert zero (`:1783`, `:1829`). M-A moved `sampleFormatOf` and the u16 parity refusal inside the `try`, before the view and copy. M-B moved them after the copy into linear memory. Under each, bulk, render worker and workers ran 154 of 156 with exactly those two tests red, each failing at the new assertion with `expected 2 to be +0` (one `alloc`, one `bulk_ticket`). Restored and diffed clean. Pass 8 had both mutations green.
- **Pass 8 D2, the `identity_wire` growth sentence, by measurement.** `format!("{}\\{}\\{}")` under a logging allocator, `rustc +1.97.1 -O`, 12, 12 and 15 byte strings: `alloc 12`, `realloc 12 -> 24`, `realloc 24 -> 48`, `len 41 cap 48`. That is what the rustdoc (`remote.rs:2972-2977`) now says. See N1 for the ordering it leaves unstated.
- **Pass 8 D1, the `auto_window` routing rule, against the code.** The rustdoc (`auto_window.rs:1006-1011`) now conditions the histogram route on each sampled stored value, with the cap and stride named. `auto_window_histogram` walks indices `0, stride, 2 x stride` with `stride = len.div_ceil(sample_budget(1))`, the same stride `add_frame` uses (`:277`), and returns `None` at the first sampled value `histogram_index` rejects. Invalid padding and an empty frame are refused by the histogram route in the pool's order (`add_frame` checks padding first, then empty), so "identical either way" holds for those refusals too.
- **Pass 8 D3, Area F's identity sentence.** `.claude/plans/F-325-design.md:942-944` now says three UIDs and two delimiters by five pushes into one exact reservation, which is `remote.rs:2979-2989`.
- **Pass 8 N1 citations.** `bulk.ts:501` and `:675` are the two `ExportUnavailable` throws. `session.rs:1773` is `remember_u16_frame`.
- **Whole area once more.** The decode worker's u16 selection (`stack-decode.worker.ts:445-450`), its facts check against the f32 length, `meta.bytes` as the sent wire's length, and the body scratch reachable only through `runFetch`, whose next call waits on `fetchChain` until the previous `enqueue` has staged and copied the body. `remote.rs:1661-1690`: the sample buffer is sized once per staged instance, so `samples.len() / 2` is this frame's wire, the reservation happens at the first all-exact decode, and `write_u16_wire` refuses a remainder or a wire of another length. The percentile route's length refusal (`:1637-1639`) before `positive_percentile_window_samples`, whose bit filter matches `v > 0.0 && v.is_finite()` on subnormals, both zeros, infinities and NaN payloads. `LutDescriptor`'s identity and hand-written `PartialEq`. `sessionBulkSink.commitAllocatedU16`'s stale-ticket and stack-key refusals, a thrown refusal leaving the ticket to the caller's `releaseAllocated`. `pixel-pipeline.md:289-295` and `:397-408`, and `use.html:797`.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `git write-tree`, `git status --short` | worktree | Executed now, start and end | `339e3672...`, no unstaged tracked change |
| `git diff 7aa50b13 339e3672` | worktree | Executed now | decode area: plan, two rustdocs, `bulk.test.ts` |
| `cargo test -p ocelli-pixel --lib --test auto_window_histogram --test percentile_window_samples` | copy, sources touched | Executed now | exit 0, 59 passed 1 ignored, 5 passed 1 ignored, 13 passed |
| `cargo test -p ocelli-cache --lib` | copy | Executed now | exit 0, 44 passed, 1 ignored |
| `cargo test -p ocelli-wasm --no-default-features --features decode-worker --lib --test decode_equiv --test remote_independent` | copy | Executed now | exit 0, 38 passed 1 ignored, 1 passed, 58 passed |
| `npx vitest run` bulk, stack-decode.worker, stack-render.worker, stack-workers | copy, shared `node_modules` | Executed now | exit 0, 4 files, 187 passed |
| M-A, refusals moved after `alloc` inside the `try` | copy, restored and diffed | Executed now | exit 1, 2 failed (the two named tests), 154 passed |
| M-B, refusals moved after the copy into linear memory | copy, restored and diffed | Executed now | exit 1, 2 failed (the same two), 154 passed |
| `format!` growth, orders 12/12/15 and 15/12/12 | standalone file, `rustc +1.97.1 -O`, removed | Executed now | `12, 24, 48` and `15, 30, 60` |
| Pass 6 to 8 mutations, sweeps and probes on unchanged sources | pass 6 to 8 receipts | Prior receipt | not re-run |

## Defects

None.

## Smells

None.

## Nitpicks

### N1, the `identity_wire` growth sequence depends on an order the rustdoc does not state

`crates/ocelli-wasm/src/remote.rs:2973-2976` says "a triple of two 12-byte UIDs and one 15-byte UID reserves 12 bytes and then regrows to 24 and 48". That holds when the 15-byte UID is second or third. With the 15-byte UID first (the study UID), the measured sequence is `alloc 15`, `realloc 15 -> 30`, `realloc 30 -> 60`. "Copying the bytes already written twice" also reads a `realloc` as a copy, which the probe did not measure (an allocator may grow in place). The rationale (one exact reservation against several) is unaffected. Naming the order, or saying "regrows twice", would make it exact.

### N2, the decode worker fallback test's parity comment, carried from pass 8 N2

`packages/core/src/stack-decode.worker.test.ts:819-822` says the 26-byte length passes "the parity rule", which is `bulk.ts`'s rule and is never reached by this test. The decode worker's parity check is on the f32 length. The test still discriminates.

Pass 8 N3 (the body scratch keeps the largest body read) is a stated memory trade and is not re-raised.

## Verified clean

- Every pass 8 finding is closed: D1 and D3 by reading against the code, D2 by measurement, D4 by M-A and M-B going red at the new assertions, N1's two citations by `sed`.
- The decode-area Rust and TypeScript suites listed above, green on the reviewed tree.
- The whole-area re-read listed under Acceptance challenged. No `as` cast, `#[allow]` or `unsafe` among the added lines of the area.

## Limitations and handoff

- Not run: `boundary.wasm.test.ts` (needs a `wasm-pack` build), `tests/auto_window.rs` (about 995 s), the ignored exhaustive and timing tests, all on sources unchanged since their prior receipts.
- The `format!` measurement is native `x86_64` on the pinned toolchain, not `wasm32`. The rustdoc says "on the pinned toolchain" and makes no target claim.
- Session-side citations in Area E and the AC8 and AC9 session tests are the session reviewer's.
- No browser, GPU or real wasm boundary evidence is claimed. Worker and sink tests use fakes.
- A clean bounded review of the decode area. It is not completed acceptance or sprint readiness.
