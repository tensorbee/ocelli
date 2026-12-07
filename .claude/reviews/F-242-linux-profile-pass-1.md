# F-242 worker profiling review, pass 1

**Reviewed**: checkpoint c237d76378b33340e6906b34adccee720b88d703 plus
the working changes to tools/bench/src/mpeg2_bench_browser.mjs and
tools/bench/tests/mpeg2_bench_test.mjs. The browser module SHA-256 was
db2b47d4024c0f9e4474b5020fd49fbb2c1c16d0ca856e50e1e04f7f26bef2b6.
**Author / reviewer**: f242_mpeg2 worker / root integrator. Separate agents.
The reviewer authored none of this instrumentation.
**Result**: 0 defects, 0 smells, 0 nitpicks in this bounded change.

## Acceptance challenged

AC17 diagnostic attribution, not its frame-rate acceptance. Independently
derived interleaved requests begin at 0 and 3 ms, settle in reverse order
at 10 and 17 ms, then issue another request at 21 ms. Expected roundtrips
are 17 and 7 ms and the next idle interval is 4 ms. An unknown reply must
not settle a request. A refusal and an unfinished request must remain
distinguishable from successful publication.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| Node 24.13.0, direct tools/bench/tests/mpeg2_bench_test.mjs | Reviewed working files | Now | 0, six cases pass |
| Independent Node helper challenge | Production profileVideoWorker body extracted without imports into an isolated data module | Now | 0, reverse reply order, unknown id, refusal, pending request and repeated stop match independent expectations |
| Controlled mutation | Same isolated helper with worker_roundtrip_ms set to zero | Now | Expected assertion rejection observed, production source untouched |

## Defects

None in the reviewed instrumentation.

## Smells

None in the reviewed instrumentation.

## Nitpicks

None.

## Verified clean

The injected worker factory is an existing loadVideo option. The observed
show/shown message forms and presentedIndex field match the production
video worker. Requests retain their object and transfer-list identities.
Profiling restores postMessage and removes its listener during cleanup.
The serialized function uses no module closure. Durations are explicitly
message roundtrips, including decode, conversion, publication and messaging,
and do not claim isolated Rust decode cost. The separate diagnostic entry
does not set the AC17 real-time acceptance field.

## Limitations and handoff

No real browser or release artifact was exercised by this review. It does
not review the whole checkpoint, qualify the proposed scheduling repair,
close AC17, establish physical canvas identity or supply a feature receipt.
The worker owns the next actual release profiling run, then any repair and
its fresh independent review. Final speed acceptance remains assigned to
the approved Mac host near the end of S50, per the operator.
