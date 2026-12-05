F-202 completion pass 4: 0 defects, 0 smells, 2 nitpicks. Verdict: clean of defects and smells. Every audit 3 finding is closed on this tree, S1's measurement now goes red standalone, every gate is green and both CSP probes pass. The AC10 block below is the evidence of record for the AS_BUILT entry. The two nitpicks are comment wrapping and one unexplained fixture constant, and neither blocks completion.

Tree: `ocelli-wt/f202`, branch `work/f-202-glm-s49`, HEAD `04991fffc852ef7ae17ec7d2cef2fd67ca392d51`, tree `74a439b3587677a19b94aae2341bb840457e5eec`. Native builds used `CARGO_TARGET_DIR=ocelli-wt/target-f202-audit`, and the wasm32 modules, the trap probes and the viewer-browser gate used `target-f202-audit-wasm`. `NODE_OPTIONS` named a missing preload (`restore-node-options.cjs`), so every node command and gate ran with it unset. The one mutation was restored with `git checkout` and all four modules were rebuilt before the gates of record. The `target/` that each gate created at the worktree root (`codec-wasm-plain`, `codec-wasm-simd`, `f216-runs`, `vendor-tests`, then `f245-launcher-debug`) was removed. `git status` is as found apart from this report: untracked `.venv`, `node_modules` and `tools/bench/node_modules`.

## Nitpicks

- **N1. The commit's own rewrap left four comment lines broken in the way audit 3's N4 just closed.**
  - `crates/ocelli-wasm/tests/remote_independent.rs:2261` breaks early at "answer `decode`, never".
  - `:2322` runs to 93 columns ("the header read refuses it. The bounded parse and the stage's registry lookup both accept").
  - `examples/folder-viewer/tests/browser/worker.mjs:1908` runs to 85 columns ("... not something this row measures. The refused").
  - `examples/folder-viewer/tests/browser/remote-display.mjs:143` breaks early at "registry lookup accept the body".
- **N2. The fixture still writes `7` as the fragment's first word, and no comment says why now.** See `remote_independent.rs:2350` (`fragment.extend(7_u32.to_le_bytes())`) and `remote-display.mjs:164` (`fragment.writeUInt32LE(7)`). The old text explained the 7 as the cause. The new text, which is correct, says the length check refuses the fragment before any count is read, so the 7 has no effect. A reader who sees it will wonder whether it matters. One clause would settle it: "the leading 7 is never read".

## Confirmations

**S1, the shared trap-probe module.**
- `trap-probe.mjs` lines 11 to 61 against `HEAD~1:worker.mjs` lines 505 to 556, diffed: the code is identical apart from the two added `export` keywords. `REPO` resolves `new URL("../../../../", import.meta.url)` from the same directory, so it names the same root.
- `worker.mjs` no longer references `REPO`, `join`, `existsSync`, `statSync`, `readdirSync` or `spawnSync`. `fileURLToPath` is still imported and is still used at `:1980`. The trap cases still call `ensureTrapProbe("decode")` and `("render")` at `:1016` to `:1018`, and the gate printed AC25 and AC26.
- `remote-display.mjs:1736` to `:1741` rebuilds both probes before the armed viewer starts and throws by name on a failure.
- `trap-probe.mjs` has no `main` and runs nothing when imported. No script enumerates `tests/browser/*.mjs`, and the arm already leaves helpers such as `aspect.mjs` imported but not registered, so it needs no row in `bin/ocelli.sh`'s `viewer-browser` arm.
- **Measured.** I replaced the check at `crates/ocelli-wasm/src/remote.rs:742` with `let _ = requested_instance_identity(object, &expected);`, rebuilt only `pkg-decode` (`bin/ocelli.sh wasm-decode`, exit 0) and left the 14:02 `decode-trap-probe` and 13:55 `render-trap-probe` on disk. A standalone `node remote-display.mjs` then rebuilt both probes itself (log: "Your wasm pkg is ready to publish at crates/ocelli-wasm/target/decode-trap-probe", then render-trap-probe). It went red with exit 1, a timeout at `remote-display.mjs:1792`, the AC3 stage sentence, and the panel read "The remote frame could not be decoded. Code wrong-uid.". That is the row's own reason, a refusal after decode. Audit 3's run on the same mutation exited 0. Restored with `git checkout crates/ocelli-wasm/src/remote.rs`, then all four modules were rebuilt.

**S2, the release row.**
- The comment at `worker.mjs:1902` to `:1911` claims only count-after-call. It says outright that resolve-once is read in review and is not measured.
- The log line at `:1963` is "S1: a refused release does not count", and the gate printed it.
- No tracked file still carries the old two-property sentence (`git grep` finds nothing).

**N1.** `F-202-design.md:2402`, the `browser` row, now names `worker.mjs` and `remote-display.mjs`, "both registered in `bin/ocelli.sh` under `viewer-browser` before `launcher.mjs`". That is true at `bin/ocelli.sh:379` to `:380`.

**N2.** `remote_independent.rs:2255` to `:2256` now cites PS3.5 6.2 and 9.1. That matches `requested_instance_identity`'s doc at `crates/ocelli-dicom/src/dicomweb.rs:302` to `:307` (the 6.2 one-NULL pad rule and the 9.1 syntax rule), and `remote.rs:742` is that call.

**N3.** I read `crates/ocelli-codec/src/rle.rs` myself.
- `HEADER_LEN` is 64 (`:7`).
- `parse_header` returns `InvalidCodestream` on `src.len() < HEADER_LEN` (`:91` to `:92`), before it reads the declared count at `:94`. The count is only reached at `:96`, where a mismatch would be `FrameMismatch`.
- Both fixtures build a 28-byte fragment: 4 bytes plus 24 zeros in Rust, `Buffer.alloc(28)` in the browser twin. The four stated places now give the length as the cause: the doc at `:2258` to `:2261`, the assertion message at `:2295`, the fixture doc at `:2320` to `:2322`, and the fragment comment at `:2347` to `:2348`. The browser comment at `remote-display.mjs:141` to `:143` says the same.
- PS3.5 G.5's header is sixteen 32-bit words, which is 64 bytes, so the citation is right.
- `cargo test -p ocelli-wasm --features decode-worker --test remote_independent`: 31 passed, including `stage_body_refuses_a_wrong_expected_uid_before_any_decode`, whose positive control asserts `Err("decode")`.
- `git grep` finds no tracked file still saying "7 RLE segments", "one-to-fifteen" or "segment count is what".

**N4.** The two paragraphs at `remote_independent.rs:2493` to `:2497` and `:2569` to `:2573` are rewrapped and no longer break early. N1 above covers new lines, not these.

Nothing else in the diff is wrong.

## Gates and checks on this tree

| Command | Exit | Result |
|---|---|---|
| `bin/ocelli.sh wasm`, `wasm-decode`, `wasm-video`, `wasm-mpeg2` (target `-wasm`, after the restore) | 0, 0, 0, 0 | 2223929, 2429812, 3090445 and 3182385 bytes |
| `python3 scripts/pin_and_size_check.py --with-size` | 0 | Read myself. The path scan has zero hits over all four modules. Render 2,223,929 against baseline 2,207,285, ceiling 2,317,649. Decode 2,429,812 against 2,429,812, ceiling 2,551,302. Decode gzip 1,040,926 at level 9, recorded 1,040,926, ceiling 1,092,972. Video 3,090,445 against 3,092,466, ceiling 3,247,089. MPEG-2 3,182,385 against 3,177,941, ceiling 3,336,838 |
| `bin/ocelli.sh gate --floor`, first run | 1 | `wasm` failed in `decode_graph_check`. The message was "video graph: the video graph links crates outside the reviewed route: Blocking waiting for file lock on package cache". Three other agents' cargo processes on the host held the shared package-cache lock, and cargo's lock notice was read as a crate name. That is the environment, not F-202 |
| `bin/ocelli.sh gate --floor`, rerun | 0 | ALL GREEN, 30 gates. vitest: 83 files passed. The "FAIL: wasm path scan" line is the unit test's planted refusal in a temp checkout |
| `bin/ocelli.sh gate viewer-browser` (bounded 5400 s) | 0 | ALL GREEN. Every F-202 line printed, including "AC3: the armed wrong-uid flag is refused at the stage, before decode, and retains the drawn frame", AC25, AC26 and "S1: a refused release does not count" |
| `cargo test -p ocelli-wasm --features decode-worker --test remote_independent` | 0 | 31 passed |
| `npm run build -w @ocelli/core`, `npm run build -w @ocelli/example-viewer` | 0, 0 | built |
| `node examples/folder-viewer/csp-probe.mjs` (bounded 590 s) | 0 | 7 PASS |
| `node examples/viewer-react/csp-probe.mjs` (bounded 300 s) | 0 | 15 passed, 0 failed, 0 not run |

Module hashes were read after every gate and are unchanged from the post-restore build. They are also equal to audit 3's, which is expected, because this commit changes no source that a module compiles.

Outside the diff: `scripts/decode_graph_check.py` treats any cargo output line as a crate name, so a busy package cache on a shared host reads as a graph violation. It is a refusal, so it fails closed, but it names the wrong thing. It is not F-202's to fix.

Mutation run, restored with `git checkout`:

| Mutation | Command | Exit | Result |
|---|---|---|---|
| AC3: identity check removed, only `pkg-decode` rebuilt, stale probes on disk | `node remote-display.mjs` standalone | 1 | the suite rebuilt both probes and went red at `:1792` with "could not be decoded. Code wrong-uid." |

## AC10 record

```
AC10 probe evidence, F-202 final tree.
Source: commit 04991fffc852ef7ae17ec7d2cef2fd67ca392d51 (branch work/f-202-glm-s49, completion audit 3 fixes over the sprint/s49 merge 913b5f1a), tree 74a439b3587677a19b94aae2341bb840457e5eec, clean apart from untracked dependency directories.
Builds served: bin/ocelli.sh wasm and bin/ocelli.sh wasm-decode, exit 0.
  crates/ocelli-wasm/pkg/ocelli_wasm_bg.wasm 2223929 bytes, sha256 49de157648de7763...
  crates/ocelli-wasm/pkg-decode/ocelli_wasm_bg.wasm 2429812 bytes, sha256 f67ad69894f14788..., equal to ci/wasm-decode-size.json artifact_sha256
  (also built, not served by the probes: pkg-video 3090445 bytes, sha256 12984c0c7d1ff388...; pkg-mpeg2 3182385 bytes, sha256 ae5ce266d8e656d3...)
  npm run build -w @ocelli/core and npm run build -w @ocelli/example-viewer, exit 0.
  The folder probe's release viewer came from ensureViewerBinary("release", true), cargo build --release -p ocelli-folder-viewer.
Host: macOS 27.0.1 (26A434), Apple Silicon (arm64), probe-pinned Chromium 151.0.7922.34, 2026-11-28.
node examples/folder-viewer/csp-probe.mjs: exit 0, 7 PASS (pages, worker-policy, tampered, compressed 7 rows, region, save, no-wasm-unsafe-eval).
node examples/viewer-react/csp-probe.mjs: exit 0, 15 passed, 0 failed, 0 not run. decode-in-worker PASS: samples 4 (one f32 modality sample), parse_count 1, page without 'wasm-unsafe-eval', worker and module with it, 9 requests, no render module, no violation.
```

If N1 or N2 is answered with a change limited to comments, the served builds stay the same, but the source identity in this block must move to the completion commit.
