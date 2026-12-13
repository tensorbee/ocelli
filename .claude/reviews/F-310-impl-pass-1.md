# F-310 implementation, review pass 1

Reviewer: independent agent, not the author.

Tree reviewed: staged `937e76b7138057b1f0f91f12a8d7bb5fd000ab51`. Mutations ran
in a private worktree under the scratchpad, since removed. The canonical
index was not touched.

**Count: 0 defects, 2 smells, 3 nitpicks.**

## What was executed

| Check | Result |
|---|---|
| `cargo test -p ocelli-folder-viewer --lib` for the five AC18 tests | 5 pass |
| `cargo test --test native_video_capability` | 2 pass |
| `cargo clippy -p ocelli-folder-viewer --all-targets -D warnings` | clean |
| `node --test` on changed, mpeg2-scrubber-case-receipts, chrome-identity, native-video-capability | 5, 78, 10, 15 pass |
| `test_verify_ledger`, `test_sprint_workflow`, `test_guard_readers`, `test_guard_catalogue` | OK |
| `gate prose` | green |
| `gate guards` | every probe red as declared, exit 1 for two reasons outside the diff, below |

## Mutations

| Mutation | Result |
|---|---|
| `store_frame` ignores the hold (`&& false` on the find) | 4 red |
| `compare_route` does not call `release_compare` | 2 red, both `serve.rs` tests |
| `timed` pushes a problem on every profile | 3 red in `changed.test.mjs` |
| `observeNetwork` reads the body of any answered request | 1 red, the superseded 409 test |

Each AC's own claim holds.

## Smells

### S1. The per-page cap releases a hold that the page's live compare still needs

- **Where:** `examples/folder-viewer/src/held.rs:2143-2170` `hold_for_compare`, together with `page.html:6315`, where `ensureFile` returns an already posted id without a hold.
- **Trigger:** compare X posts a and b with holds, then the user changes b to c before X sends its compare, so X is retired and never settles. Compare Y names a and c. `ensureFile(a)` hits `filePosts` and places no hold. `ensureFile(c)` posts with a hold, so the page now has three holds. The cap releases the oldest, which is a, the file Y is about to read. A decode of a then retires a's bytes.
- **Expected:** `docs/lld/dicom-ingest.md:426` says "its next compare releases an abandoned one", so the hold on b should be the one that leaves.
- **Actual:** the hold on a is released. A probe test written in the scratch worktree failed with `live compare Y lost a to the cap`. Its steps: post a and b with holds, post c with a hold, `store_frame(a)`, then assert `file_bytes(a).is_some()`.
- **Consequence:** Y's first compare can answer 410 and fall back to the one retry. The answer is still correct, so this is a smell and not a defect, but it is the failure the hold exists to remove, and the LLD sentence is false for this ordering.
- **Smallest regression:** the probe test above, added to `compare_hold_tests`.
- **Possible fixes:**
  - Drop the cap. Holds are already charged to the budget and reachable by eviction, and forget and page forget release them.
  - Or have the page renew the hold on an id it reuses.

### S2. `capability_evidence` accepts an `available` record that `decideNativeVideo` can never produce

- **Where:** `scripts/verify_ledger.py:1015-1057`.
- **Trigger:** on Linux, write `target/viewer-browser/capability-<tree>.json` with `host: "linux"`, `expected: "none"`, `backend: "none"`, `registered: false`, `primed: null`, `state: "available"`, `reason: null` and `profile: "equipped-native"`. `binarySha256` can be `"x"`.
- **Expected:** refused as malformed. `.claude/commands/verify.md` says the record "refuses when it is absent, malformed or for another tree". The record is self-contradictory under `native-video-capability.mjs`'s closed table, since `available` there requires a registered and primed backend equal to a non-`none` `expected`.
- **Actual:** `capability_evidence` returned `('linux', [])`. The ledger entry has no `unavailable`, so the trailer claims native video on a Linux tree. The same happens with `registered: true, primed: false`, and with `host: "darwin"` recorded on this Linux host. The gate path itself cannot produce such a record: `decideNativeVideo` refuses Linux with a backend, and `--host` has no CLI override. So this is defence in depth at the ledger, which is the last reader before the trailer.
- **Smallest regression:** a `test_verify_ledger.py` case with `native_record("linux", True)` overridden to `backend: "none"`, which must refuse.
- **Fixes:**
  - Require the `available` state to have `backend == expected != "none"`, `registered is True` and `primed is True`.
  - Require `binarySha256` to be 64 hex characters.
  - Optionally require `host` to equal the recording process's platform.

## Nitpicks

- **N1.** The compare hold is placed only when the compare sheet makes the post itself. On the first attempt, a file already in `filePosts` carries no hold. On the retry, a post another caller has in flight is shared without the header, as the comment at `page.html:6297` says. The retry is therefore narrowed, not closed, against the traced race. Holds whose `File` entry was evicted also stay in `compare_holds` until the page's next compare or forget. Each is a few bytes, but a page that never forgets leaves up to two forever.
- **N2.** `verifySuperseded` (`mpeg2-scrubber-case-receipts.mjs:129`) refuses a superseded request with no answer. The plan's amendment asks for that. But `video-folder-page.ts` `#json` passes the abort signal to `fetch`, so an unanswered superseded request is a designed product outcome. Command 04 can therefore still fail on a fast supersede. It passed 5 of 5 in the author's runs.
- **N3.** D-38 says the gate summary and the run state "record `unavailable=native-video@<host>`". Only the trailer carries that literal. The gate prints `UNAVAILABLE native-video on <host>`, and the run state stores a list of objects.

## Questions the lead asked

1. **AC18 accounting:**
   - Two compares on the same id: `release_compare` removes every hold on the id, and `release_compare_hold` passes the frame count on when another hold remains. The third test covers this.
   - Forget and page forget remove holds, and the second test checks that used bytes return to 0.
   - Bytes retained under a hold stay in the LRU and are charged, so the cache ceiling holds and eviction still reaches them.
   - A page that never compares again keeps its retained bytes until eviction, a forget, or its next compare hold.
   - The cap can release a live compare's hold, which is S1.
   - Ids are freshly allocated per post with no dedup, so a hold never crosses pages in practice.
2. **AC19 tee:**
   - It applies only to 200 `/video-want` and `/video-source` JSON bodies. Each is a few hundred bytes, and they are kept per page for one case.
   - When the page cancels a superseded 200, the copy branch still drains a body the server has already written. This does not change what the receipt checks: status, ack fields and the pixel boundary.
   - The wrapped `Response` loses `url` and `redirected`, and the client reads neither.
   - The copy is a fallback for CDP's loss only. It proves nothing about the product that a run without it would not.
3. **AC17 on the Mac:**
   - `equipped-native` keeps the 1000 ms wait and bound.
   - `OCELLI_F262_PROFILE` reaches `changed.mjs` through `workflow-gate.sh`'s export and `standing-capture.py`'s `native_telemetry`.
   - `viewer_browser_capture` refuses `portable` together with `OCELLI_F262_EQUIPPED=1`, and `decideNativeVideo` refuses a Mac without VideoToolbox, so a Mac cannot fall into the observation path under the gate.
   - The default `portable` makes a bare manual run on the Mac lenient. That is outside the gate.
4. **Forging native on Linux:**
   - The gate path refuses, through the host table and the closed report parse, and `--host` cannot be set from the CLI.
   - `standing-capture` cross-checks the supplied record against a fresh run of the hashed binary at capture and again at seal.
   - The ledger accepts a hand-written contradictory record, which is S2.
5. **D-38 against the code:** agrees, apart from N3. Windows is refused in `gate viewer-browser` under equipped mode and in `--sprint` and `--all`, naming F-312.

## The three Linux flakes

Plausibly unrelated to this diff:
- `page.html` changes only `ensureFile`, `postFile` and `countedFilePost` when a caller passes `"compare"`. Every other caller sends the same headers as before.
- The server changes behaviour only for `X-Ocelli-Hold: compare`.
- `marks.mjs`, `segmentation.mjs` and `fusion.mjs` do not use the compare sheet and do not read `OCELLI_F262_PROFILE`.
- marks pass9 fails under `portable` as well, so it does not depend on the profile.

This was not proved by a run on the parent tree, since the browser was out of scope for this pass.

## The guards gate

Every probe went red as declared, including the new `ledger.*`, `native-video.*` and `standing-capture.*` probes. The gate still exited 1, for two reasons outside the diff:
- This reviewer wrote this file while the harness ran, and the harness refuses any untracked change in the repository.
- The floor profile took 646.6 s against its 637.0 s ceiling. Clippy and cargo test were running on the same host in parallel.

A rerun on an idle host is still owed.

## Not exercised

- `gate viewer-browser`, `gate --floor` and any browser run.
- The Mac half: AC2 and AC10.
- The forget-keeps-hold mutation, beyond reading the test.
