# F-318 implementation, review pass 1

Reviewer: independent agent, not the author.

Tree reviewed: staged diff on HEAD `3ce8ea23`, `examples/folder-viewer/src/serve.rs` only, 21 lines (`close_refused` and its call in the refusal arm of `connection_session`). No plan file exists yet, so the review is against the defect as the lead described it. Everything ran in a private worktree under the scratchpad with its own `CARGO_TARGET_DIR`, since removed. The canonical worktree, its index and its `target/` were not touched. No browser was run.

**Count: 0 defects, 1 smell, 2 nitpicks.**

## What was executed

| Check | Result |
|---|---|
| `cargo test -p ocelli-folder-viewer --lib`, fix applied | 352 pass |
| `cargo test -p ocelli-folder-viewer --tests`, fix applied | every binary green |
| `cargo clippy -p ocelli-folder-viewer --all-targets -- -D warnings` | clean |
| Target test `acquired_overlay_wire_blends_only_the_accepted_revision_after_the_presentation_mask`, `close_refused` disabled (pre-fix) | 7 of 30 red, all `os error 104` |
| Same test, shutdown kept, drain removed | 0 of 30 red |

## Refusal shapes, measured

Throwaway raw-socket tests against `handle_connection_with`, run in four modes by an environment switch inside `close_refused`: none (pre-fix), shutdown only, drain only, and the staged fix. The refused request is `POST /preview` with an unparseable `X-Ocelli-Frame`, which `parse_header` refuses with a 400 before any body is read.

| Shape | Pre-fix | Shutdown only | Drain only | Staged fix | Server thread, staged |
|---|---|---|---|---|---|
| No body | ok | ok | ok | ok | 0.4 ms |
| Headers and 20000-byte body in one write | reset | ok | ok | ok | 1.7 ms |
| Same, looped 30 times | 30/30 reset | 0/30 | not run | 0/30 | |
| 200 KiB body, over `BUSY_DRAIN_CAP` | reset | ok | reset | ok | 12.7 ms |
| `Transfer-Encoding: chunked`, 20000-byte chunk | reset | ok | reset | ok | 0.5 ms |
| Header that never ends, 40000 bytes | reset | ok | ok | ok | 2.0 ms |
| Declared body never sent, client holds the socket | ok | ok | ok | ok | 204 ms |
| Read reply, wait 30 ms, write 10000, wait 30 ms, write 10000 | second write EPIPE | second write EPIPE | not run | both writes ok | 61 ms |

Findings from the table:

1. Correct on every shape. The server has no chunked decoding at all: a POST without `Content-Length` is refused as `length`, `declared_length` is 0, and no drain runs. The client still reads the reply and a clean EOF, because the write half is already shut.
2. The read-side fix comes from `shutdown(Write)`. The FIN goes out after the reply and before any reset, so a later reset no longer replaces the EOF. The drain protects the client's writes. Without it, a client still sending its body after the close gets EPIPE, as in the last row. Both halves are load-bearing and the doc comment describes both.
3. Blocking. Each read waits at most `BUSY_DRAIN_WAIT`, and an idle client costs 204 ms. A client dripping one byte every 199 ms can hold the thread for up to 64 KiB of gaps, about 3.6 hours. A 20-byte drip at 150 ms held it for 3.0 s. Unlike the busy path, this thread still holds one of the 32 connection slots (`ConnectionGuard` lives across `connection_session`). This is not a new exposure class. The header read already allows `HEADER_CAP` bytes at up to 15 s (`READ_TIMEOUT`) per gap, and an accepted body allows up to `BODY_CAP` at the same rate, both far longer. No finding.
4. Keep-alive. `close_refused` runs only in the refusal arm, which already returned and whose reply already says `Connection: close`. Non-refusal paths are untouched. The existing tests that shut their own write half see the drain end at once on EOF, and all pass.
5. `pending` after a mid-body refusal. `fill_body`, `fill_prepared` and `native_video_route` clear or split `pending` before some refusals, so `close_refused` takes the `None` branch and drains up to the cap. A pipelined next request left in `pending` can at most cause a drain for its own declared body. Harmless.

## Smells

### S1. No regression test, though a deterministic one exists

- **Where:** `examples/folder-viewer/src/serve.rs:562`, the new `close_refused` call, with no test beside it.
- **Trigger:** a client writes headers and a 20000-byte body in one `write_all` before the server reads, on a route refused from headers. The server's first read takes at most 8 KiB, so about 12 KiB stays unread in the kernel at close.
- **Expected and actual:** with the fix, `read_to_end` returns the 400 and a clean EOF, 30 of 30. With `close_refused` removed, it returns `Connection reset by peer (os error 104)`, 30 of 30. The implementer judged a reliable test infeasible. The shape the lead proposed, reading the reply before writing the body, does not discriminate: it reads cleanly pre-fix as well, because nothing is unread at close.
- **Contract:** CLAUDE.md, a test that would fail if the code were wrong. The only guard today is the intermittent segmentation test, which fails about one run in 13 and passes 0 of 30 when only the drain is removed.
- **Smallest regression:** two `serve.rs` tests. (a) The one-write shape above asserts `read_to_end` is `Ok` and the reply begins `HTTP/1.1 400`. This goes red when the shutdown is removed. (b) Read the reply, sleep 30 ms, write 10000 bytes, sleep 30 ms, write 10000 bytes, and assert both writes succeed. This goes red when the drain is removed (EPIPE), since the 200 ms drain window covers both writes.

## Nitpicks

- N1. `examples/folder-viewer/src/serve.rs:81-86` and `:2203-2208`: the `BUSY_DRAIN_CAP` and `discard_busy_body` docs still say "after a 503" and "The 503 is already written". Both now also serve every header-time refusal.
- N2. The 503 busy path in `handle_connection_view` (`serve.rs:500-516`) drains without shutting the write half first. So an over-cap or chunked body still resets there, which this story's shape fixes for the refusal arm. This predates the story and the `BUSY_DRAIN_CAP` comment declares it. It is worth one line or a filed follow-up, since `close_refused` is now the better helper for both call sites.

## Not exercised

Browser clients, macOS, and the IPv6 listener. The slow-drip bound was computed rather than run to completion.
