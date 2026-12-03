S49 rssfix pass 1: 0 defects, 1 smell, 3 nitpicks.

Reviewed: commit 8f015ada on work/s49-rss-glm (`git diff HEAD^ HEAD`), one file, `examples/folder-viewer/src/serve.rs`. Brief `t-s49r.body`, bisect `rss-bisect/NOTES.md`, implementer report in `t-s49r/log.txt`.

## Checks run by the reviewer

| Command | Exit |
|---|---|
| `bin/ocelli.sh test ocelli-folder-viewer` | 0, 328 lib tests and every integration suite green |
| `bin/ocelli.sh clippy ocelli-folder-viewer` | 0 |
| `bin/ocelli.sh fmt` (`cargo fmt --all --check`) | 0 |
| `python3 scripts/prose_check.py` | 0, clean over 2208 files |
| `window.mjs` under `with-timeout.sh 900` | 0 |
| `marks.mjs` under `with-timeout.sh 900` | 0 |

No viewer left running. `target/f216-runs/` written at the worktree root by the suite run was removed.

## Mutations, each restored with `git checkout` of serve.rs only

| # | Mutation | Result |
|---|---|---|
| M1 | cache hit re-reads the file | red, `library_bytes_read_once_then_served_shared`: "two requests drove 2 reads" |
| M2 | a failed read inserts an empty entry | red, `library_cache_refuses_outside_paths_and_never_caches_them`: "a failed read was cached", and the video closure row |
| M3 | entry keyed by the request path, not the resolved file | red, read-once row |
| M4 | `shared` drops the owner, empty body | red, read-once row and two existing route rows |
| M5 | a refused path enters the map | red, bound row: "/lib/ocelli-core/index.test.js entered the cache" |
| M6 | a refused path drives a read through the seam | red, bound row: "drove a read" |

## What holds

- **Bound.** Only `library_reply_through`'s resolved `file` reaches the map, after the `let Some(file) = file else` refusal, so a key is always one of eight fixed module paths, dcmjs's one build, or `packages/core/dist/<name>.js` with `<name>` taken from `LIBRARY_FILES` and not from the request. Traversal (`/lib/ocelli-core/../x.js`), unknown names, the test file and a suffixless name are refused before any read (bound row, M5, M6). DICOM, folder and every non-`/lib/` path never reach this function, the dispatcher only sends `/lib/` here, and the three trap-probe prefixes still go to the uncached `trap_probe_reply`. Arming is a process `OnceLock`, and armed and unarmed resolve to different directories, so they never share a key. The held set is roughly 15 MB today (four wasm binaries and glue, dcmjs 1.3 MB, dist about 1.9 MB) and cannot grow with traffic.
- **Reply bytes and headers.** `write_reply_by` takes `Content-Length` from `reply.bytes().len()` and writes `reply.bytes()`, and `Reply::bytes` now returns the shared slice for `ReplyOwner::Library`. Content-Type comes from the same match arms. `Cache-Control: no-store` is fixed for every reply, and no `error`, `source` or policy header is set on a library 200, before or after. No other `ReplyOwner` match is exhaustive, so nothing else changes. The refusals keep their status, code and message.
- **Failures are not cached.** That matches the old behaviour of re-reading on every request, so a missing build still answers `X-Ocelli-Error` and serves once it is built, with no restart.
- **Concurrency.** There is one mutex, used only by `library_reply`. It is never nested, the read closure takes no lock, and poisoning is recovered with `into_inner`. A cold read holds the lock, so other `/lib/` requests, hits included, wait for the duration of one local file read, once per file per process. No other route touches it.
- No `unsafe` and no `as` cast. The only arithmetic is none.

## Smell

**S1. A rebuild while the viewer runs is now served stale, and can be served as a mix of two builds.** Before this commit every `/lib/` request re-read the file, so `npm run build -w @ocelli/core` or `bin/ocelli.sh wasm` / `wasm-decode` / `wasm-video` / `wasm-volume` followed by a page reload gave a worker the new build. Now each file is pinned to the bytes of its first successful read for the life of the process. Worse than stale: a file first requested before a rebuild stays old, while one first requested after it is new. For example, a lazily imported core module, or a video module glue fetched before the rebuild and its `_bg.wasm` fetched after. A fresh worker realm can then link a module graph, or a wasm-bindgen glue and binary pair, from two builds. That is a silent wrong-build hazard in the one viewer this project uses to look at pixels.

No tracked workflow relies on fresh reads. `npm run dev` (`bin/folder-viewer-dev.mjs`) builds core and then the viewer, with no watch phase. The `viewer-browser` gate and the runbook build before any viewer starts, and every suite starts its own viewer. No suite rewrites a served file while its viewer runs. The page's own missing-library messages already say "then start the viewer again". README line 237's "after that build, reload the page" is the Vite boundary demo, not this server. So this is not a defect against a documented behaviour. It is an undocumented change from fresh to pinned, though, and the doc comment on `LIBRARY_BYTES` justifies it as "build outputs a restart re-reads", which only holds if the operator knows to restart.

Smallest fix that keeps the memory win: store `(len, modified)` from `std::fs::metadata` beside each `Arc<[u8]>`, and re-read and replace the entry when either differs. A stat per request allocates nothing, the map stays bounded by the same key set, and the old freshness comes back. The read-once row would gain a step: rewrite the file with a different length and expect the new bytes and a second read, in place of today's step that pins the old bytes. If the operator prefers pinning, the README's folder viewer section should say that a library or wasm rebuild needs a viewer restart.

## Nitpicks

- **N1.** `/mark-documents.mjs` is one of the three per-open fetches the bisect names (NOTES.md, "every page open gains GET /mark-documents.mjs"), and it still copies its 66,347 byte `include_str!` with `.to_vec()` on every request (serve.rs line 853 onward). That is small next to dist and dcmjs, and the measurement shows the regression gone without it. A `&'static [u8]` owner would make it zero-copy like the library replies, if the brief's "library and module files" was meant to cover it.
- **N2.** The `library_root` doc comment (serve.rs line 972 to 973) still says "`/lib/` reads under it at request time". It is now "at the first request for each file".
- **N3.** `Arc::<[u8]>::from(Vec<u8>)` copies the read into a new allocation, so a cold read briefly holds each file twice. It happens once per file per process and does not affect the bound. It needs no change, and is noted only because the commit message says "re-allocates nothing" while this path allocates twice once.
