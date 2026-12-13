# S52 completion metadata, review pass 12

**Reviewed**: the unstaged `examples/folder-viewer/src/serve.rs`
change on feature commit `719094b3c25bb16a6c4d93774c5496b5e61d5085`,
with the earlier preparation changes staged. The scoped diff SHA-256
is `3b3b7c44ebe3b4ce11fea8ed9f16fb9f17f4b4e0d8f30d2fb4e6ab19aaaf0945`.
The first equipped failure was on staged tree `834c4a691a1c`.

**Author / reviewer**: the Codex lead authored the repair. Independent
Codex reviewer `/root/pass7` authored none of it.

**Result**: 0 defects, 0 smells, 1 nitpick.

## Acceptance challenged

F-318 AC1 to AC3 require the server to deliver the complete refusal and
EOF on header-time 400 and busy 503 paths, and to let a slow client
finish a body inside the existing drain window. Both terminal callers
write the reply before invoking `close_refused`. The write half still
closes before any drain. The new read-half shutdown is the last stream
operation after either the bounded drain or the no-body branch. Accepted
requests and the keep-alive path never call the helper.

## Evidence

| Case | Recorded exit or observation |
|---|---|
| First equipped `gate --sprint` on `834c4a691a1c` | Exit 1. The F-318 unread-body test reports reset, Mac errno 54 |
| Mac lead baseline, unread-body 400 regression | 84 resets in 300 runs, all errno 54, in `09-f318-baseline.log` |
| Mac lead candidate, three focused F-318 tests | All three pass in `09-f318-candidate.log` |
| Mac lead candidate, repeated unread-body 400 and over-cap 503 | Zero failures in 300 runs each in the same candidate log |
| `git diff --check -- examples/folder-viewer/src/serve.rs` | Exit 0 |

The production change is one shutdown call. The existing body cap and
read wait are unchanged, and the tests retain their original assertions.
The failing test now includes the body size on its error path.

## Nitpicks

- **N1.** The comment at `serve.rs:2233-2234` describes discarding
  all remaining queued input. Scope this explanation to the Mac behavior
  that motivated the repair. Rust's portable shutdown contract covers
  the local read half. It does not guarantee a queue purge or a clean
  peer EOF on every platform. [Rust Shutdown](https://doc.rust-lang.org/std/net/enum.Shutdown.html)

## Limitations and handoff

The stress receipts above were executed by the lead on macOS and
inspected in this review. The existing Linux F-318 records predate the
added read-side shutdown. This pass ran no browser or cross-platform
tests. The unpaced segmentation stress log reports 119 failures and
its retained error samples show errno 49, an address allocation failure.
That run establishes no AC5 verdict. The lead's paced AC5 rerun and
equipped staged-tree verification remain separate evidence.
