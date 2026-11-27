# F-202 slice T, independent review pass 1

Reviewed tree: HEAD `3a55c454`, "F-202, slice T, the real wasm trap rows AC25 and AC26 with test-only arming, and the AC13 More row". I read the AC25, AC26 and AC13 rows of `.claude/plans/F-202-design.md`, the Scope item 3 arming paragraph (lines 1295 to 1314), the S2 CI paragraph (lines 2236 to 2250) and the lead rulings at the end.

## Defect

**D1. The recovery's "exactly one new instance fetch" is not asserted, and the count it is compared against includes a CORS preflight.** `examples/folder-viewer/tests/browser/worker.mjs:611` to `:613` counts every upstream request whose path contains `/instances/<uid>`, with any method. `:640` to `:641` then sets `pickFetches` from one plain pick and requires only `>= 1`. `:656` and `:708` assert that the recovery equals `pickFetches`.

I added a temporary log and measured `pickFetches = 2` on this tree: one `OPTIONS` preflight plus one `GET`. The provider's Accept value is not CORS-safelisted, so every instance retrieval is preflighted. The row says "records exactly one new instance fetch in the network log", and the test proves something else.

- A recovery that issues two GETs under a cached preflight still gives 2 and passes. A double refetch is green.
- Chromium caches a preflight with no `Access-Control-Max-Age` for 5 s. A recovery that lands within 5 s of the first preflight records 1 and fails while the code is correct. The green result depends on timing.

Fix: count `method === "GET"` only. Assert that the pick is exactly 1 and that the recovery is exactly 1. Assert that the trap itself adds 0, which `:653` already does.

## Smell

**S1. The trap code assertion cannot tell a read record from the fallback.** `worker.mjs:647` and `:701` assert `traps[0].code === 1`. `PANIC_FALLBACK_CODE` is `ERROR_CODE.Panicked`, which is also 1 (`packages/core/src/panic.ts:189`, `errors.ts:40`). A worker that never read the record, because `memoryHolder` was null or the record failed to parse, posts the same reply. So the browser case does not prove "reads the record with no export call", which is the AC25 obligation. The S03 review recorded the same gap for the unit fixtures. The code path is right: `decode-worker.js:333` to `:347` and `render-worker.js` around `:530` read memory through the cached pointer and length and make no export call. Only the evidence is missing.

Fix: under arming only, give the trap reply something only a parsed record carries, such as the record's message length or a `recorded: true` bit, and assert it in the browser case.

**S2. Any value of `OCELLI_TEST_ARMING` arms, including `0` and the empty string.** `examples/folder-viewer/src/serve.rs:1096` uses `var_os(...).is_some()`. An operator who writes `OCELLI_TEST_ARMING=0` to be explicit gets a server that serves the trap builds and injects the bootstrap. That is the wrong way for a security toggle to fail. Fix: arm only on exactly `1`, and add a unit case on the pure form showing that `0` and the empty string stay unarmed.

**S3. The new `wasm-pack` presence check sits mid-chain and misreports earlier failures.** `bin/ocelli.sh:339` is `... && npm run build --workspace @ocelli/core && command -v wasm-pack >/dev/null || { echo "wasm-pack is not installed..."; return 1; }`. `&&` and `||` have equal precedence and group left to right, so if `"$0" wasm`, `"$0" wasm-decode` or the core build fails, the block still runs and prints "wasm-pack is not installed". The gate still returns 1 but names the wrong cause. The panic arm at `:240` has this pattern only as its first command, where it is correct. The check is also redundant here, because `"$0" wasm` already needs wasm-pack. Fix: drop the check, or wrap it as `{ command -v wasm-pack >/dev/null || { ...; return 1; }; } &&`.

**S4. "The body gone from the page" is not asserted.** AC25 requires that the trap fires after `stage_body` succeeds, with the body already staged in the trapped instance and gone from the page.

- By code this holds. `page.html` `remoteDisplay` transfers `owned.body` (`transfer = [body]`), the provider's take at `packages/core/src/dicomweb-viewer.ts:1309` to `:1322` hands it over, and the trap point is after `stage_body`, `stage_kind` and `stage_presets_json` in `decode-worker.js:812` to `:828`.
- The browser case does not show it. It goes straight to a re-pick, which refetches regardless. A page that kept a copy of the body and could redisplay without refetching would pass.

Fix: after the trap, assert that Display is unavailable, or that the provider reports no staged body, before the re-pick.

## Nitpick

- **N1.** `worker.mjs:223` `ensureTrapProbe` tests only that `ocelli_wasm_bg.wasm` exists. A local run outside the gate can use a stale probe build, or a build whose glue file is missing. The gate path rebuilds both, so CI is unaffected.
- **N2.** `serve.rs:6700` `f202_trap_arming_unarmed_trap_routes_answer_test_arming` reads the real process environment through `get_reply`. `cargo test` run from a shell that exports `OCELLI_TEST_ARMING` goes red for a reason the code does not have. Run the route half through `trap_probe_reply(.., false)`, or state the precondition in the test.
- **N3.** The unarmed browser check fetches the unarmed page and glue over HTTP. It never loads the unarmed page with `?ocelli-test-trap-decode` to show that `window.__ocelliTestFlags` stays undefined. This is safe as built, because the unarmed glue has no probe export, but the "flags inert" claim has no direct case.
- **N4.** The More worker decode section (`more.html` `#worker`) says Partial and describes the showcase path. It does not repeat the matrix row's gap list. Nothing in it is false, but AC13 asks the section to match the row.
- **N5.** The socket-destroying close in `tests/browser/dicomweb.mjs:164` to `:173` is harmless. Its comment cites node-side fetch keep-alive, but `worker.mjs`'s node-side fetches go to the viewers, not the upstream. Either the comment names the wrong client or the change is unneeded there. The relay change in `worker.mjs` is justified, because node does fetch through the relay origins.

## Verified clean

**Security of the arming**
- Without `OCELLI_TEST_ARMING` the server is unarmed:
  - Both `/lib/*-trap-probe/` prefixes go only to `trap_probe_reply`, which answers 404 `X-Ocelli-Error: test-arming` before touching the filesystem (`serve.rs:851` to `:856`, `:1153` to `:1160`).
  - `library_reply(.., false)` serves `pkg` and `pkg-decode` with the production messages.
  - `served_page_source` returns `PAGE` byte for byte.
  - Trap paths are exact matches, with no traversal.
- The unarmed page never sets `__ocelliTestArming`. Its flag reader (`page.html:1126`) and `remoteTestTrapArm` return `undefined`, so no `testTrap` field is sent.
- The workers trap only when the served glue exports `panic_probe_trigger`. The production builds do not export it. The release suite asserts this: the unarmed decode glue does not contain `panic_probe_trigger`.
- The panic-probe builds go to `crates/ocelli-wasm/target/{decode,render}-trap-probe`, which is gitignored (`.gitignore:30`, confirmed with `git check-ignore`). No size gate reads them.
- The armed policy is computed over the armed text on both the configured path (`ServeContext::new`) and the cached path (`write_reply_by`). The leaked `&'static str` keys the cache stably. `configured_main_policy(armed, &[])` is exactly what `page_policy` computes, so the unit comparison against `page_policy(PAGE)` differs only by the bootstrap hash.

**AC25 and AC26**
- The browser cases drive the real wasm traps:
  - The armed module routes serve glue containing `panic_probe_trigger` at the URLs the workers already import.
  - A trap is posted only on `instanceof WebAssembly.RuntimeError`.
  - The page shows the refetch sentence.
  - Both workers are terminated (`remotePairPoisoned`), and a new spawn id follows.
  - The local canvas pixels are unchanged across the render trap.
  - The respawned remote canvas draws `[0, 64, 128, 255]`. The first remote display never drew, so the rebind is proven.
- Mutation results:
  - Page flag consumer forced to disarm (`return false`): `worker.mjs` went red with a timeout waiting for the failure sentence at `:644`.
  - Server arming forced off (`... && false`): it went red on "the armed page carries no arming bootstrap".
  - Both files were restored with `git checkout` and the release viewer rebuilt.

**AC13**
- Every gap the row names is true today:
  - One decode worker per pair (`remotePairEnsure`).
  - One staged instance at a time.
  - No worker-side prefetch.
  - `bindCpuCanvas` only.
  - `MAX_STAGED_BYTES` of 64 MiB, including the resolved sample buffer (`crates/ocelli-wasm/src/remote.rs:92` to `:94`).
  - Local tools unavailable on the remote frame.
  - No window on colour under D-29.
  - Presets compared by the `"linear"` string (`remoteParsePresets`).
- The cornerstone `hardwareConcurrency / 2` claim is marked as carried and not re-verified.
- No story ID appears in the new product copy, apart from the existing delivery column.
- The F-245 partial sentence is gone, and the table of contents says partial.
- The `use.html` and README text match the code.

**CI and the gate**
- The CI `viewer-browser` job has the wasm32 target and wasm-pack, and runs `bin/ocelli.sh gate viewer-browser`.
- That gate arm builds both trap modules with the remap config before the first suite.
- The multi-origin CORS in `dicomweb.mjs` falls back to the single configured origin when `origins` is absent, so the existing suite's answers are byte-identical and not weakened.

**Commands, all green**
- `cargo test -p ocelli-folder-viewer`
- `cargo clippy -p ocelli-folder-viewer --all-targets -- -D warnings`
- `cargo test -p ocelli-wasm --no-default-features --features decode-worker`
- `cargo fmt --all --check`
- `npm run lint`
- `npm run typecheck`
- `npx vitest run examples/folder-viewer`: 546 tests passed
- `bin/ocelli.sh gate viewer-browser`: ALL GREEN, with the AC25 and AC26 lines printed
- `bin/ocelli.sh gate docs`
- `bin/ocelli.sh gate guards`
- `python3 scripts/prose_check.py`
- the parse-based duplicate scan: clean

F-202 slice T, pass 1: 1 defects, 4 smells, 5 nitpicks.

Verdict: not clean. D1 and S1 to S4 need a fix round.
