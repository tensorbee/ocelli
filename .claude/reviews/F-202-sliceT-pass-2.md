# F-202 slice T, independent review pass 2

Reviewed tree: HEAD `b2f3bf59`, "F-202, slice T fix round 1, one GET per fetch, the panic record told from the fallback, arming on 1 only, and the body gone after the trap", answering `.claude/reviews/F-202-sliceT-pass-1.md`.

## Defect

None.

## Smell

None.

## Nitpick

- **N1.** The AC26 render case in `examples/folder-viewer/tests/browser/worker.mjs` does not assert that the trap itself adds 0 GETs, which the AC25 case does. The recovery count is taken from `beforeTrap`, so a trap that fetched once plus a recovery that fetched once still goes red at 2. Only a trap that fetched once followed by a recovery that fetched none would pass, and the re-pick always fetches. Adding the one line would make the two cases symmetric.
- **N2.** `wasmSourcesMtime` in `worker.mjs` walks only `crates/ocelli-wasm/src` and its `Cargo.toml`. A change in a dependency crate such as `ocelli-core` or `ocelli-pixel` does not mark a local probe build stale. The gate rebuilds both probes before the suites, so CI is unaffected. This narrows pass 1's N1 but does not close it.

## Verified clean

**D1, one GET per fetch**
- `instanceFetches` counts only `request.method === "GET"` on `/instances/<uid>`. The synthetic upstream records `req.method` (`dicomweb.mjs:59`), so an `OPTIONS` preflight never counts, whether or not Chromium's preflight cache is warm.
- Both cases assert that the pick is exactly 1. Both assert that the recovery is exactly 1 new GET since `beforeTrap`. AC25 also asserts that the trap adds 0.
- Mutation: `remotePairPoisoned` set a page flag, and the next `fetchSelectedInstance` call site fetched twice while the flag was set. `worker.mjs` went red at `:712` with "the recovery fetched the instance 2 times, not exactly once" (2 !== 1). The pick assertion stayed green on the same run, so the fix tells a doubled recovery from a normal pick. Restored with `git checkout`, and the release viewer was rebuilt by the final gate run.

**S1, the panic record told from the fallback**
- `takeTrap` in both workers adds `recorded: record.location` only when `readPanicRecord` returned a record and the served glue has `panic_probe_trigger` as an own export. The fallback path has `record === null`, so it can never carry `recorded`.
- The browser cases assert the exact keys `["kind","code","recorded"]` and a `lib.rs:<line>:<col>` location, which is the probe's `assert!` site in `crates/ocelli-wasm/src/lib.rs`.
- Production glue with a readable record still posts the plain `{ kind, code }` shape, and the existing strict `toEqual` cases (`decode-worker.test.ts:784`, `render-worker.test.ts:2225`) keep that shape pinned.
- Mutation: forcing the record read to null in both workers (`memoryHolder === null` and `instanceExports === null` replaced with `true`) failed both probe-build unit cases on the missing `recorded: "probe.rs:7:5"`. The plain-code cases stayed green, which is exactly the gap pass 1 named. Restored with `git checkout`.

**S2, arming on exactly "1"**
- `test_arming` goes through `arming_from_env(var_os(..).as_deref())`, which is `value == Some(OsStr::new("1"))`.
- `test_arming()` is the only reader of `OCELLI_TEST_ARMING` in the binary (`git grep`). Its three call sites are the trap routes, the module routes and `served_page_source`. `ServeContext::new` computes its policy through `served_page_source`, so nothing else can arm.
- `f202_trap_arming_arms_only_on_the_exact_value_one` passes `"1"`, `"0"`, `""` and `None` as arguments and never reads the environment.
- Mutation: replacing the comparison with `value.is_some()` turned that case red with `the value "0" armed`. Restored with `git checkout`.
- The browser suite arms with `OCELLI_TEST_ARMING: "1"`.
- Pass 1's N2 is closed: the unarmed route case now calls `trap_probe_reply(.., false)` and `served_page_source_arming(.., false)`.

**S3 and S4**
- `bin/ocelli.sh`: the mid-chain `command -v wasm-pack || {..}` is removed, and a comment explains why. The `&&` chain now reports each earlier failure as itself, and `"$0" wasm` still needs wasm-pack.
- AC25 asserts that `remoteProvider.readStagedInfo()` is non-null after the pick and null after the trap. `takeStagedInstance` sets `#staged = null` and transfers the body (`dicomweb-viewer.ts:1311` to `:1322`), so the null proves that the Display took the provider's only hold.

**metadata.mjs AC10, strengthened rather than weakened**
- The AC10 traps run over the real decode trap-probe glue routed by `armTraps`, which exports `panic_probe_trigger`, and each trap is the first trap of a fresh instance.
- The old check required the exact keys `["kind","code"]`. The new check requires the exact keys `["kind","code","recorded"]` and a `lib.rs:\d+:\d+` location. It is still an exact key match, and it now also demands the read-record evidence, so a fallback reply fails where it used to pass.

**Pass 1 nitpicks**
- N1: the staleness check now requires both the glue and the binary to exist. The narrower remainder is recorded above as N2.
- N2: closed, see S2 above.
- N3: the unarmed page is loaded with `?ocelli-test-trap-decode`, and the case asserts that both arming globals stay undefined. The case passed in the gate.
- N4: the More `#worker` paragraph now lists the row's gaps:
  - one decode worker against the reference's pool, marked carried
  - one staged instance
  - no worker-side prefetch
  - CPU raster only
  - the 64 MiB bound
  - no readout, measurement, links or annotations on the remote frame
  - no window on colour
  - window functions compared by value strings

  No story ID appears in it.
- N5: the comment now names the browser pages' keep-alive connections.

**Commands, all green, with `CARGO_TARGET_DIR=/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/target-f202`**
- `cargo test -p ocelli-folder-viewer`: 323 unit tests and the integration suites passed, including the five `f202_trap_arming_*` cases.
- `cargo clippy -p ocelli-folder-viewer --all-targets -- -D warnings`
- `cargo fmt --all --check`
- `npm run lint`
- `npm run typecheck`
- `npx vitest run examples/folder-viewer`: 546 tests passed.
- `bin/ocelli.sh gate viewer-browser`: ALL GREEN, with the AC25, AC26 and unarmed lines printed.
- `bin/ocelli.sh gate docs`: ALL GREEN.
- `python3 scripts/prose_check.py`

The gates created `target/` inside the worktree (`f216-runs`, `f245-launcher-debug`, 1.2 GB). I removed it afterwards. Git status is as I found it, apart from this report.

F-202 slice T, pass 2: 0 defects, 0 smells, 2 nitpicks.

Verdict: clean. D1 and S1 to S4 are fixed, each fix was confirmed by a mutation that turned red, and the two nitpicks are optional.
