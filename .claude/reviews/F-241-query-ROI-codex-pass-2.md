# F-241 C2b CPU readback wire repair review

Immutable full tree `fb8bca3ccfcfeca87453f680d84311c47c9184a1` over flawed `5022cc0bbdbc91f011e2d1c8ed15feb13643b29f`, with whole C2b baseline `2b0b586ce815defa3f1ce464213ce6bce01a00f9`. Worktree `/private/tmp/ocelli-s48-f241-query-glm`. Read prior math/resource reviews, author record, frozen source and named final mutation logs. No tests, builds, browser, GPU, measurements or mutations run by this reviewer.

**0 defects, 0 smells, 1 nitpick.** The material output-length defect closes. Prior clean resource disposition carries through unchanged allocation/math source. Bounded whole C2b CPU source is acceptable with the documentation nit below. Session/export/runtime and shipping artifacts remain unaccepted.

## N1. Payload comments incorrectly include the header

New POINT_ROW_PAYLOAD, REGION_ROW_PAYLOAD and REFUSAL_ROW_PAYLOAD comments at query_engine.rs54-67 say the payload includes the8-byte header. The actual correct values52/144/32 exclude that header. Payload consists of32-byte common fields plus20/112/0 outcome bytes. Adding the separate8-byte header yields total rows60/152/40. Correct those comments and the matching author receipt wording to prevent a future serializer/decoder author following the inaccurate description. No constants or serialized bytes need changing.

## D1 closure

RowEcho no longer stores an input payload length. Its write_common accepts the output payload value selected by the outcome: point52, region144, refusal32. The input accessor is removed and query.rs SHA256 equals the accepted point/parser baseline. Resource limits, reservations, geometry, mask membership, statistics and lifecycle validation are unchanged by this repair. Result maximum remains prefix12 plus point60 plus region152 equals224.

The new reply walker reads declared lengths, advances by8 plus each payload, and requires exact EOF. Its literal expectations independently require52/144/32 rather than copying the implementation constants. Six packets exercise successful point/region in both orders, successful region with refused point in both orders, and successful point with refused region in both orders. In particular refusal-first cases must step40 to reach the succeeding row. Each packet is legal under the parser: exactly two records, one of each kind, distinct ids1/2 and equal epoch/frame/revision target tuples. No test relies on rejected duplicate-kind, same-id or mismatched-tuple setup to claim a wire failure.

The additional rectangle (1.5,-0.5)..(2.5,1.5) selects column2 in both rows of the3x2 fixture, flat pixels2 and5. Its count2 and full area2 match raw channel pairs R30/60, G60/120, B9/18. Means45/90/13.5, population deviations15/30/4.5 and respective min/max literals are independently correct. The paired point(0,1) carries raw40/80/12 and is read after the full152-byte region row. This distinguishes row stride and channel statistics from first-row-only or point-derived results, without windowing/clipping or a duplicated statistics provider.

## Evidence limits and source identity

The final-source header-only52-to32 mutation log runs the intended reply-walker test and fails with `the declared payload lengths do not reach exact end`, with194 other tests filtered. It is an actual consumer-framing failure, not compilation, zero selected tests or malformed input22. The author records exact restore from the fixed snapshot and a green target, then195 passing native video-worker tests. Earlier compiler/default-zero-test/invalid-envelope attempts are not credited as negative evidence. Root independently reproduced the old source's32-versus52 defect and cross-row control and was replaying the final checks at assignment. Those are separate root receipts, not this reviewer's executions.

Only query.rs and query_engine.rs differ from5022. query.rs is byte-identical to accepted baseline, SHA256 `bf24f28ac03ff9dde9ff6a432a1048419dc19bbbe71f594591837db613ae2528`. Final engine SHA256 is `66a940944d049665ffa83cc1a63e39323ae9547cba2794670a4e333e2fd2987b`, matching the recorded fixed snapshot. No new resource/dependency or parser policy change occurs in this repair. The earlier six-file C2b component remains test-only with a dev-only geom dependency. Actual Session commitment/source binding, ticket/busy handling, exported ABI, worker adoption, TS consumer and matched browser/runtime proof remain subsequent obligations.

# F-241 C2b wire documentation closure

Reviewed immutable full tree `1f00779e4dd0635789248a04e00f95f153025d54` against `fb8bca3ccfcfeca87453f680d84311c47c9184a1` in `/private/tmp/ocelli-s48-f241-query-glm`.

**0 defects, 0 smells, 0 nitpicks. N1 closes.** The complete Git delta changes only the three payload-constant comments in query_engine.rs. No executable tokens, tests, parser, math, allocation, capacities, dependencies or public interfaces changed.

The comments now correctly exclude the8-byte header:32 common payload bytes plus20/112/0 outcome bytes give payload lengths52/144/32, with total rows60/152/40. The temporary author record's scope paragraph and three outcome bullets use the same correct distinction and explicitly qualify the followup as documentation-only.

The prior material wire repair and clean resource review therefore carry forward unchanged. This is a bounded whole-C2b test-only CPU source disposition. It does not accept Session ownership/ticket integration, an exported ABI, shipping wasm, TS/worker consumers, browser or runtime behavior. Root's seven prior checks/probes on fb8 and its final-tree verification are separate evidence. No tests, builds, measurements, browser sessions or mutations were run by this reviewer.

Final immutable query_engine.rs SHA256: `0c0b4973c93bdea2753a8df6810c167512e543690389ebbfcc5944b0f0cbfdbe`.

Coordinator disposition: accept bounded whole-C2b CPU engine at1f00779e4dd0635789248a04e00f95f153025d54, 0D/0S/0N after documentation closure. Root seven checks all passed on this final tree with stable source, receipt /private/tmp/S48-F241-root-query-engine-1f00779e/results.json. Independent actual-source probes on executable-identical fb8b passed the declared-length walk and cross-row RGB statistics, receipt /private/tmp/S48-F241-root-ROI-independent-probe/results-fb8b.json. Final legal-packet header mutant is credited, earlier default-feature zero-test and malformed-packet failures are not. Source-only resource bounds are not measured process memory. No actual Session adapter, exported query ABI, shipping wasm, TS/worker/browser or whole-feature approval, integration, ledger, commit or push.
