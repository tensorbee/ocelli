# F-241 private query worker independent review, pass1

Reviewed immutable tree `ad1bb8fe45fdfe44a38e1a36b6d61470bc6d023e`
against accepted codec base `1dffce3774f49929408ef09e409ca224d084c5a7`.
Reviewer: Codex implement_plane_provider, independent of the worker author.
Inspection used Git objects, not the worktree undergoing controlled mutation.

Disposition: **0 defects, 0 smells, 0 nitpicks** within the worker transport
and protocol slice. No main query facade, actual wasm/native ABI runtime,
Chrome or whole-feature acceptance is supplied by this review.

## Physical target and observation ownership

The handler uses the accepted private packet inspector, checks the outer id
against the original first row and qualifies the shared captured tuple against
acceptedEpoch, canvasRevision and presentedIndex. Terminal/released/missing
producer states return0/17/21. Old source/effect/frame tuples refuse16 before
allocation. A null physical association returns21. Input normalization and
geometry remain the accepted codec/native providers, with no polygon graph
rebuilt inside the worker.

Query itself is synchronous through source qualification, bulk write, native
readback copy and post. It calls no show, Scroll/apply_commands, recovery,
state/metadata getter, global error getter, ring drain or publication entry.
It advances no source, presentation, request fence, canvas revision or physical
association. Query replies contain only the owned bounded scalar readback or
a static worker-side code, never exception text or decoded pixel buffers.

A candidate B awaiting native support does not alter the worker's accepted A
association. A query still reaches the native observer under A's captured
identity. If native B has already replaced A before its opened result is
adopted by the worker, the accepted native C3 source/Session qualification
still refuses old-labelled data independently. Worker epoch labels alone
are not substituted for that actual native check.

## Ticket transaction and immediate result copy

The operation-local CommandSink captures only a successful allocation's own
ticket. Its fallback apply_commands refuses, so private query kinds cannot
reach the global viewport command catalogue. writeCommands builds the input
view after allocation inside the permitted bulk module. applyAllocated calls
video_query synchronously, bounds the returned length to12..224, copies the
returned bytes immediately, then returns a command-transport success count.
A native refusal envelope remains data, not a failed command count.

Matching cleanup runs after the copy. This handles Busy14 leaving our input
unconsumed as well as a normal query having consumed it. Native release_bulk
uses ticket identity, so releasing the captured old ticket cannot drop another
operation's current/foreign slot. Allocation refusal captures no ticket and
releases nothing. Write/native/readback-copy exceptions are cleaned through
submitCommands and the outer local failure path. Post failure produces the
query's own static0 outcome when transport still permits it, without replaying
native work or entering playback onError.

The response transfers the copied buffer. The worker retains neither a wasm
view nor a normalized polygon after the synchronous call. The native result
is copied before release can overwrite or relocate it. This fits the approved
small readback-copy allowance and supplies no process-memory observation.

## Independent lifecycle/consumer challenge

Consider accepted source A with physical sample0, followed by Scroll5 clearing
native commitment while the old canvas is still visible. The worker's physical
association can legitimately still qualify sample0. The handler forwards that
observation once to native, preserves native unavailable21 and performs no
selection or recovery. Its body contains no path to turn decoder history or
copy_state.sliceIndex into a substitute successful observation.

Now overlap this with B's pending open and an owned-query Busy14 result. B's
open intent is not touched by the operation-local query sink. Matching query
cleanup releases only its captured ticket, including the unconsumed Busy case.
If a different native slot has become current, ticket equality preserves it.
B can therefore complete through the unchanged open pipeline, after which A's
old tuple refuses at the worker. The added tests exercise these combinations
through the actual worker handler with explicit mock native outcomes and call
counters. They do not claim to construct a real native Session commitment.

## Tests and exact scope

The three-path diff changes only video-protocol.ts, video.worker.ts and its
focused test file. Existing accepted codec/native/main product source remains
unchanged. Protocol carries one query batch with the original first-row id and
one querySettled response, and adds the synchronous native export shape.
The existing post helper only adds the optional transfer list overload.

The tests distinguish mixed52/144 scalar output, both input orders,64080-byte
polygon transport, safe ids above2^32, physical stale/null states, pending open,
visible/current selection split, native refusal preservation, foreign and Busy
cleanup, copy-before-release and real structured-clone detachment. Fault cases
cover native throw, short/long result, result copy, input write, post and failed
allocation, followed by a valid later query. The positive mixed observation
checks independent raw triples and population statistics, not a codec
roundtrip standing in for native values.

The author's52 focused tests, final core checks, scoped guards and physical
frame-guard mutation remain separate executed evidence. I ran no additional
build, suite, mutation, browser/GPU, benchmark, timing, RSS/HWM or security
check. Final matched wasm/worker runtime and the public facade's independent
point/ROI supersession and original-batch correlation still remain required.
No implementation or acceptance of those missing consumers follows here.

## Coordinator acceptance

Accepted bounded worker tree `ad1bb8fe45fdfe44a38e1a36b6d61470bc6d023e`.
All seven frozen-tree checks returned0 with stable source hashes, including917
core tests, types, lint and four scoped normal guards. There are52 worker
controls,27 added for query transport. Real structured-clone transfers detach
owned sender buffers. Readback copy precedes matching release, including
Busy/foreign-ticket cases. This uses a controlled native module, not a real
newly built wasm artifact.

Disabling only the worker physical-frame guard failed the intended stale-frame
assertion with exit1. Exact source was restored and all52 worker controls
passed with exit0. Receipt:
`/private/tmp/S48-F241-root-query-worker-ad1bb8fe/mutation.json`.
Public query methods, original-batch survivor correlation and actual matched
wasm/browser acceptance remain separate work. No feature completion or
canonical product integration is claimed.
