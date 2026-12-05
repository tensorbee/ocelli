S49 rssfix pass 3: 0 defects, 0 smells, 0 nitpicks.

Reviewed: commit 26a3c9f7 on the rssfix worktree (`git diff HEAD^ HEAD`), one file, `examples/folder-viewer/src/serve.rs`, against `S49-rssfix-pass-2.md` S1 and N1. Implementer report is the tail of `t-s49t/log.txt`.

## Checks run by the reviewer

| Command | Exit |
|---|---|
| `bin/ocelli.sh test ocelli-folder-viewer` | 0, 669 passed across lib and integration suites, zero `FAILED` |
| `bin/ocelli.sh clippy ocelli-folder-viewer` | 0 |
| `bin/ocelli.sh fmt` | 0 |
| `python3 scripts/prose_check.py` | 0, clean over 2210 files |

`CARGO_TARGET_DIR=/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/target-rssfix` was exported for every run. The suite run wrote `target/f216-runs/` at the worktree root, which I removed. No viewer, server or browser was started.

## Mutations, each restored with `git checkout` of serve.rs only

Run with `cargo test -p ocelli-folder-viewer --lib -- library mark_documents`. The baseline run is 7 passed.

| # | Mutation | Result |
|---|---|---|
| P2 | the read error after a successful stat inserts an empty entry under the current stat and serves an empty 200 | red, "a read error after a stat answered 200 None" |
| P2c | the same branch inserts the empty entry but still answers the 404 | red, "a failed read replaced the held entry" |
| P2d | the same branch serves the held entry when there is one | red, "a read error after a stat answered 200 None" |
| F1 | drop the length comparison | red, "the equal time row served stale or wrong bytes" |
| F2 | drop the modification time comparison | red, "the newer time row served stale or wrong bytes" |
| F3 | a hit never serves the held entry | red, read-once "two requests drove 2 reads" and "unchanged requests drove 6 reads, expected four" |
| F4 | on a metadata error, serve a held entry before reading | red, "the metadata error row served stale or wrong bytes" |
| F5 | a re-read also inserts a second key | red, "the cache does not hold exactly the resolved file" |

## What holds

- **S1 closed.** The new row keeps the file on disk, so `metadata` succeeds and only the read-after-stat branch runs. It checks the 404, the `library` code and the message, exactly one read (7), the held entry still holding the `= 5` bytes, then a recovery through the real read that serves `= 7` and counts the re-read (8). P2, the pass 2 mutation, now goes red, and so do the two neighbouring variants, so a cached empty entry is caught whether it is served at once or on the next request. The hand count is right: `export const index = 7;\n` is 24 bytes, equal to the held entry's length, and the held time is the fixed 1_900_000_000 instant while the fresh write takes today's time, so the recovery is driven by the time alone as the comment says.
- **N1 closed, no race introduced.** The stat now precedes `cache.lock()` and the hit path under the lock is a lookup and two compares. A read always happens after its own stat, so stored bytes are never older than the stored stat. A rebuild between stat and read stores new bytes under the old stat, which the next request's stat no longer matches, costing one extra read and never pinning stale bytes. Two requests interleaving across a rebuild converge the same way: the one holding the older stat misses on the fresher entry, re-reads the new bytes and stores them under its older stat, which the next stat corrects. Holding the lock across the stat never excluded an external writer, so the pre-N1 code had the same window. Concurrent first requests still share one read, since the second finds the first's entry under a matching stat. The static arm is unchanged apart from taking the lock inside its own arm. One mutex, never nested, and no `unsafe` or `as` cast in the diff.

## Housekeeping for the coordinator

An untracked `debug/` (1.3 GB) and `.rustc_info.json` sit at the worktree root, created at 20:03, before this review began and before the commit. They look like a cargo run with the target directory pointed at the worktree root. I left them in place because this review did not create them.
