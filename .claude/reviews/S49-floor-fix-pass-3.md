# S49 floor fix, review pass 3

- Worktree: /Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/floorfix
- Branch HEAD: a7d17226 (S49, correct the instrument limit's reason and the provenance file count)
- `git write-tree`: 6ae6fe2d06fadce42f89257a367df876402f59ce, the same before and after the gates
- Scope: `git diff HEAD~1`, closing pass 2's D1 and D2

## Disposition

**D1 (pass 2), closed.** Every sentence of the new limit in scripts/guards/catalogue.py:18350 and its rendered copy at docs/runbooks/guard-verification.md:1038 was checked against the runner and the test.

- "the did-not-end throw at runner line 422": viewer_auto_window_peak.mjs:422 is that throw, inside `signalAllChildrenAndConfirmGone` (:390 to :426). True.
- "the pgrep count throw at line 658": :658 is `throw new Error(` for the `pgrep -P returned` message, inside `measureCase` (:618). True.
- "the byte-length throw at line 748 and the padding throw at line 767": both are inside `run` (:735), at :748 and :767. True.
- "The covered_by test never drives them": the test's lifecycle modes are early, late, synchronous, empty, pgrep-error, url-error, request-error and order-control. The `empty` mode calls only `signalAllChildrenAndConfirmGone(100)`, which returns. No mode makes the pgrep fake print other than one pid in `measureCase` or survive the kill past the deadline, and nothing calls `run`. True.
- "Its vm harness fakes `http.request`, `spawn` and `execFile`": test :401, :412 and :436. True. The harness also fakes `process.kill`, `fetch` and `holdFile`, and the sentence does not claim the list is complete.
- "the line 658 and line 422 throws are reachable through `measureCase` and `signalAllChildrenAndConfirmGone` with those fakes": the harness exposes both (:359), and `childPids` and `measureCase` read pgrep only through `execFile` (:350 to :377, :650). Pass 2 measured both throws red with a harness mode each and no real process. True.
- "and no probe drives them yet": the guards gate lists five bench.auto-window-peak probes (hwm-line-count, hwm-integer, base-differences, changed-differences, case-validity) and none targets :422 or :658. True.
- "The line 748 and line 767 throws run before the first `measureCase`, inside `run`": the first `measureCase` call is :781. True.
- "which the harness does not expose because `run` starts with `ensureViewerBinary`": the harness exports four names and `run` is not one, and :736 is `ensureViewerBinary("release", build)`, an import the harness strips. True.

**D2 (pass 2), closed.** PATCH-PROVENANCE.md:601 now reads "eight of the patched `jpeg_2000` files". The F-270 list above it holds thirteen `jpeg_2000` files, and `git show --stat c0503df1 -- vendor/ritk-codecs-0.6.0/src/jpeg_2000` touches eight. True.

**Pin.** `shasum -a 256 vendor/ritk-codecs-0.6.0/PATCH-PROVENANCE.md` prints 0d94d97e1120d050a028a64ae0029148438bea78a9a1703b727fa041e4afa5c3, equal to `RITK_PROVENANCE_SHA256` at scripts/pin_and_size_check.py:125.

## Commands and exits

CARGO_TARGET_DIR=/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/target-floorfix

| Command | Exit |
|---------|------|
| `bin/ocelli.sh gate guards` | 0, ALL GREEN, prints the new `LIMIT bench.auto-window-peak` text |
| `bin/ocelli.sh gate pins` | 0 |
| `bin/ocelli.sh gate provenance` | 0 |
| `bin/ocelli.sh gate prose` | 0 |
| `shasum -a 256 vendor/ritk-codecs-0.6.0/PATCH-PROVENANCE.md` | digest equal to the pin |
| `git show --stat c0503df1` over the jpeg_2000 directory | 8 files |
| `git status --short` at the end | only the untracked node_modules symlink |

## Findings

None.

## Counts

Defects 0, smells 0, pass 2 findings closed 2 of 2.

## Verdict

Clean. The floor fix may proceed.
