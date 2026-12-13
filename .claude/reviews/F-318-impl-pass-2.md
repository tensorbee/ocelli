# F-318 implementation, review pass 2

Reviewer: independent agent, not the author.

Tree reviewed: `f318-full.patch` applied to `3ce8ea23`, `examples/folder-viewer/src/serve.rs` only. The patch has `close_refused`, its use in the refusal arm of `connection_session` and in the busy 503 path of `handle_connection_view`, the doc updates, and `mod refused_close_tests`. Everything ran in a private detached worktree under the scratchpad with its own `CARGO_TARGET_DIR`, both since removed. The canonical worktree, its index and its `target/` were not touched. No browser was run. Builds used `-j 4`.

**Count: 0 defects, 0 smells, 1 nitpick.**

## What was executed

| Check | Result |
|---|---|
| `cargo fmt --all -- --check` | clean |
| `cargo test -p ocelli-folder-viewer` | every binary green, lib 355 pass (352 plus the 3 new) |
| `cargo clippy -p ocelli-folder-viewer --all-targets -- -D warnings` | clean |
| Em-dash scan of added lines | none |

## Pass 1 findings

- **S1, closed.** Three tests in `mod refused_close_tests`, measured below. Each is deterministic and each half of `close_refused` has a test that goes red without it.
- **N1, closed.** The `BUSY_DRAIN_CAP` and `discard_busy_body` docs now describe every header-time refusal, and the cap's doc states what is still possible above it.
- **N2, closed.** The busy path now calls `close_refused`, so the write half is shut before any drain. The busy test proves it.

## Mutations, 8 runs each

Each mutation was built once, then the three tests were run 8 times.

| Mutation | (a) one write, 20000 and 3 x cap | (b) slow client | busy 503 over cap |
|---|---|---|---|
| None, the patch as sent | 8/8 ok | 8/8 ok | 8/8 ok |
| `shutdown(Write)` removed | 8/8 red | 8/8 red | 8/8 red |
| Both drain arms emptied | 8/8 ok | 8/8 red | 8/8 ok |
| `close_refused` call removed from the refusal arm | 8/8 red | 8/8 red | 8/8 ok |

This agrees with the implementer's table, and it also confirms the correction to pass 1. Without the shutdown, (b) goes red as well, because the client only sees end of stream after the drain gives up, so its late writes meet a closed socket. That is a correct failure. Both halves stay separately discriminated: the drain by (b) alone, and the shutdown by (a) and the busy test.

## Challenge cases the tests do not cover

These are throwaway raw-socket probes against `handle_connection_with`, run 3 times on the patch and 3 times on `3ce8ea23`. The results were stable across runs.

| Shape | Pre-patch | Patch |
|---|---|---|
| Busy GET, no body | 503, EOF after about 205 ms (the old drain waited out `BUSY_DRAIN_WAIT`) | 503, EOF at 0 ms, no drain |
| Busy chunked POST, 20000-byte chunk in one write, then two late writes | 503 after 207 ms, second late write EPIPE | 503 at 0 ms, first late write EPIPE |
| Busy, header that never ends, 40000 bytes | 503 then reset (os error 104) | 503 and clean EOF, server thread done in about 205 ms |
| Refusal arm, header that never ends, 40000 bytes | 400 then reset | 400 and clean EOF, about 206 ms |
| Keep-alive: a good `GET /` then a refused `/preview` with a 20000-byte body, one write | 200 then reset, the 400 lost | 200, 400, clean EOF |
| Busy slow client, 20000 declared, header only, then two late writes 30 ms apart | 503 after 206 ms, second late write EPIPE | 503 at 0 ms, both writes ok |

Judgement on the busy-path behaviour change:

1. **No drain for GET or chunked is safe.** A GET leaves nothing in the kernel beyond what the header read took, so the close has nothing to reset. The busy GET now ends 200 ms sooner. The server has no chunked decoding. A chunked client could not finish its body before the patch either, since only its first write landed. It now reads the 503 at once and gets EPIPE one write earlier. That is not a regression worth a finding.
2. **Draining a header that never ended to the cap is safe.** Both header-too-large refusals clear `pending`, so `close_refused` takes the `None` arm and reads until EOF, `BUSY_DRAIN_CAP` or a 200 ms gap. Every connection has its own thread (`serve_on_in`), so this blocks neither accept nor any other connection. On the busy path the thread holds no slot. On the refusal arm the bound is the one pass 1 already judged acceptable against `HEADER_CAP` and `READ_TIMEOUT`. The change turns a reset into a clean EOF.
3. **No change outside refusals.** In the diff, `connection_session` changes in the `ReadStop::Reply` arm only, and that arm already returned and closed. The busy path already closed. The success path, keep-alive reuse and every `write_reply` call elsewhere are unchanged. The keep-alive probe shows that a refusal after a served request (`handled > 0`) now also closes cleanly.

## Nitpick

- N1. `examples/folder-viewer/src/serve.rs:2203` (113 columns) and `:2230` (88 columns): two doc lines were edited in place and not rewrapped, so they run past their paragraphs' width. rustfmt does not touch comments, so `fmt --check` passes. This is cosmetic only.

## Not exercised

macOS, where BSD may treat the RST after the FIN differently. Browser clients, the IPv6 listener, and real non-loopback links where reordering could matter. The pass-1 slow-drip bound was not re-run.
