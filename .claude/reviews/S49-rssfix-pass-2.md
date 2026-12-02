S49 rssfix pass 2: 0 defects, 1 smell, 1 nitpick.

Reviewed: commit 3cb037d8 on work/s49-rss-glm (`git diff HEAD^ HEAD`), one file, `examples/folder-viewer/src/serve.rs`, against `S49-rssfix-pass-1.md` and the ruling on its S1, N1, N2 and N3. Implementer report is the tail of `t-s49s/log.txt`.

## Checks run by the reviewer

| Command | Exit |
|---|---|
| `bin/ocelli.sh test ocelli-folder-viewer` | 0, 330 lib tests and every integration suite green |
| `bin/ocelli.sh clippy ocelli-folder-viewer` | 0 |
| `bin/ocelli.sh fmt` (`cargo fmt --all --check`) | 0 |
| `python3 scripts/prose_check.py` | 0, clean over 2209 files |
| `marks.mjs` under `with-timeout.sh 900`, `env -u NODE_OPTIONS` | 0 |

`CARGO_TARGET_DIR` was exported for every run. No viewer of this review was left running. `target/f216-runs/` written at the worktree root by the suite run was removed.

## Mutations, each restored with `git checkout` of serve.rs only

Run with `cargo test -p ocelli-folder-viewer --lib -- library mark_documents`.

| # | Mutation | Result |
|---|---|---|
| F1 | drop the length comparison | red, revalidate row "the equal time row served stale or wrong bytes" |
| F2 | drop the modification time comparison | red, "the newer time row served stale or wrong bytes" |
| F3 | never serve the held entry, always re-read | red, "unchanged requests drove 6 reads, expected four" and read-once "two requests drove 2 reads" |
| F4 | on a metadata error, serve a held entry before reading | red, "the metadata error row served stale or wrong bytes" |
| F5 | a re-read also inserts a second key | red, read-once "the cache does not hold exactly the resolved file" |
| F6 | the static route is served without inserting it | red, "the static route never entered the shared cache" |
| F7 | the static route serves its bytes less one | red, mark-documents row |
| P1 | pass 1 M1, a hit re-reads | same as F3, red |
| P2 | pass 1 M2, a failed read inserts an empty entry and serves it, applied to the read after a successful stat | **green**, see S1 |
| P2b | the same, applied to the metadata-error branch | red, refusal row, routes row and video closure row "a missing alongside answered 200" |
| P3 | pass 1 M3, keyed by the request path | red, read-once row |
| P4 | pass 1 M4, `shared` drops the owner | red, five rows including mark-documents |
| P5 | pass 1 M5, a refused path enters the map | red, "/lib/ocelli-core/index.test.js entered the cache" |
| P6 | pass 1 M6, a refused path drives a read | red, "/lib/ocelli-core/index.test.js drove a read" |

## What holds

- **Freshness.** A different length, a same length under an explicitly newer `FileTimes` time, and a different length under an equal time each re-read and serve the new bytes, and an unchanged file is read once. The hand counts (24, 25, 27, 27, 24 bytes) and `1_900_000_000` being 2030-03-17 are right. A stat taken before the read and a rebuild landing between them stores new bytes under the old stat, which the next request's stat corrects with one extra read, so it never pins stale bytes.
- **Bound.** `insert` on the same resolved key replaces, so a revalidated read never grows the map (F5). The key set is unchanged from pass 1 plus the one fixed `/mark-documents.mjs` key, which cannot collide with a file key since every file key is under the absolute `library_root`. Refusals still return 404 before any lock or read (P5, P6).
- **Metadata error.** The fallback reads, serves and stores nothing, and a held entry for that file is neither served nor touched (F4). A missing file stats as an error and answers its `X-Ocelli-Error` code as before.
- **Concurrency.** One mutex, never nested, the read seam takes no lock, an early `return` drops the guard. A file read still happens under the lock only on a miss, now a first read or a changed stat, the same duration as pass 1's cold read. No deadlock path.
- **Marks route.** `get_reply` now sends `/mark-documents.mjs` to `library_reply`, whose static arm returns the compiled-in bytes through `shared` with the same `text/javascript; charset=utf-8` content type. `write_reply_by` takes `Content-Length` from `reply.bytes()`, and `bare` and `shared` set the same `None` for error, source and policy fields, so status, headers and body bytes are unchanged. Arming does not touch this arm. `marks.mjs` passes end to end.
- No `unsafe` and no `as` cast in the diff.

## Smell

**S1. No test can fail if a failed read after a successful stat is cached.** Pass 1's M2 guarded "a failed read is not cached". The code now has two read error branches, and every test that drives a failed read does it with the file absent, so the stat fails first and only the metadata-error branch runs (P2b red). The branch where `std::fs::metadata` succeeds and `read` fails, a path that is a directory, a permission refusal, or a file removed between the stat and the read, is reached by no test. P2 makes that branch insert an empty entry with the current length and time and serve an empty 200, and every test stays green. On that mutation a later request with an unchanged stat would serve the empty bytes for the life of the process. The code is right today. The fix is one row in `library_cache_revalidates_the_file_it_holds` or the refusal test: keep the file on disk, pass a seam read that returns `Err`, and expect the 404 with its code, then a second request through the real read that serves the file and counts its read.

## Nitpick

- **N1.** The stat runs inside the lock, so every library hit now waits on a `metadata` syscall where pass 1's hit was a map lookup. That is microseconds and needs no change. Taking the stat before `cache.lock()` would keep hits as short as before, and the stat-to-read race is already self-correcting.
