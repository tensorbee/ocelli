# F-132, worker-local GPU inference, review pass 1

The independent review agent inspected the uncommitted F-132 changes
against base `75e483d9`. Codex authored the implementation.

| ID | Severity | Finding | Resolution |
|----|----------|---------|------------|
| D1 | Defect | Checking the tier alone missed a Tier A renderer without compute support. | Reuse `GpuContext::supports_compute`. |
| D2 | Defect | The foreign-device browser control stopped at the JavaScript type check. | Retain that control and exercise genuine stale Rust leases at a live cell generation across physical device replacement. |
| D3 | Defect | Queued execution could reread a request after its caller changed which output it named. | Capture request fields and lease metadata before yielding, with a browser check that mutates the caller's object after dispatch. |
| D4 | Defect | The browser proof accepted unexpected worker message fields and kinds. | Admit only the test and renderer status records with the expected fields and scalar evidence. |

This was a read-only review. The reviewer did not run a browser or Cargo.
