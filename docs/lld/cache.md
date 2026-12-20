# Cache

**F-IDs that contributed:** F-031, F-032, F-033, F-034, F-035, F-036, F-043, F-047, F-101, F-113, F-119, F-216, F-226, F-224, F-231, F-213, F-227, F-246, F-248, F-275, F-279, F-203, F-277, F-251, F-257, F-120, F-302, F-310, F-324, F-325, F-122, F-123, F-124
**Last updated:** 2026-12-20

One budget, three tiers, explicit eviction. HLD section 8's sentence, and HLD
section 20's `Budgeted` trait and `Lru<K, V>`, made into `crates/ocelli-cache`.

This crate holds sizes and one decoded value type whose contents it carries
without interpreting. `DecodedFrame` holds an `ocelli-pixel` description and
plane as validated evidence and a sample buffer it never reads as pixels. The
crate links no `wgpu`, and is `#![cfg_attr(not(test), no_std)]` over `alloc`.

## The types

| Type | What it is |
|------|-----------|
| `Budgeted` | HLD section 20's trait. One method, `fn bytes(&self) -> usize` |
| `Lru<K: Ord + Clone, V: Budgeted>` | Section 20's struct, with `budget` and `used` spelled as section 20 spells them |
| `Admission<K, V>` | What one `insert` evicted, displaced or refused. Deviation D-24 |
| `CacheTier` | Section 8's three tiers, `Encoded`, `Decoded` and `Gpu` |
| `Pressure` | One tier's reading: the tier, the bytes used and the budget |
| `DecodedFrame` | F-032. A decoded buffer whose length and plane agree with its description, checked since F-279. Its `bytes` is the sample buffer length |
| `ImageCache` | F-032, generic over the tier's value since F-231. An `Lru<FrameKey, HeldValue<V>>` returning events. The value is the private `HeldValue<V>`, the content id beside the `V` |
| `CacheEvent` | F-032 and F-226. One variant per `Admission` field: `Evicted`, `Displaced`, `Refused`, plus `Released` from a series release |
| `RingEvent` | F-032. Section 17.3's 48-byte event envelope, `#[repr(C)]` and `Pod` |
| `HandoffMeta` | F-035. Frame identity plus the sample length a section 24 transfer must match. `#[repr(C)]`, little-endian, no samples |
| `HandoffError` | F-035. `Length` when the buffer length is not `HandoffMeta.bytes` |
| `ContentId` | F-224. FNV-1a 64 over the length-prefixed SOP Instance UID, transfer syntax UID and encoded bytes |
| `FrameSource` | F-224. What a lookup presents: the content id, the description and the plane the caller holds |
| `FrameLookup` | F-224. `Hit`, `Miss`, or `Stale` with the sample length of the frame it removed |

## Shape admission

`DecodedFrame::new` returns `Result<DecodedFrame, ShapeRejection>`. It checks
`description.sample_count()` first, then the checked container-byte count,
then exact buffer length, then plane dimensions. `ShapeError` distinguishes
`Description(PixelError)`, `Length { expected, actual }` and
`PlaneDimensions { expected, actual }`. Every rejection returns the original
sample vector in `ShapeRejection.samples`, with its allocation and contents
unchanged. A rejected value never reaches cache admission.

The description names the decoded output layout. A JPEG frame declared
YBR_FULL_422 whose decoder produces interleaved RGB needs an RGB output
description, rather than the source's subsampled description.

The committed tier's session admission checks four or twelve bytes per extent
pixel before remembering samples or inserting a cache entry. Byte products are
checked in `u64` before conversion to `usize`. A mismatch is
`SessionError::Shape`. It consumes the rejected bulk slot and preserves the
previous samples, metadata, generation, visible output and cache entry.

## What `bytes` means, which is the promise the budget keeps

**`bytes` reports what an entry costs the resource it is budgeted against, not
what it was made from.** A GPU texture reports its allocated footprint,
including whatever row padding the upload path added, and not the size of the
decoded frame it was uploaded from. A budget kept in source sizes is a number
that does not describe memory, and it fails silently, because both numbers are
plausible and only one of them is the device's.

`crates/ocelli-cache/tests/budget.rs` holds that rule down with a fixture whose
two numbers differ: a 512-row texture with 300 bytes of samples per row, padded
to 512 bytes per row, is 262,144 bytes allocated against 153,600 bytes of
source. A cache whose budget is exactly one such texture reports no bytes free
after admitting one, where a `bytes` reporting the source size would report
108,544 bytes that the device does not have.

**`V::bytes()` is read once, at admission, and never again.** It is a trait
method on a value this crate does not own the definition of, so a `V` whose
`bytes` changed afterwards would desynchronise `used` from the entries with
nothing to notice. Reading it once makes `used` the sum of the live entries'
admitted bytes, which `tests/invariants.rs` asserts after every operation of a
random sequence.

Four unit tests hold that down with a value that reports a different size after
admission, one for each place bytes are given back: `remove`, an eviction, the
replacement of a live key, and `remove_range`. They exist because every other
value in the suite is immutable, so no number of random cases can tell a cache
that kept the admitted number from one that re-reads it.

## What `insert` returns, and why it is not section 20's vector

Section 20 returns `Vec<(K, V)>`, documented as "the entries evicted to make
room, so the caller can emit events". Three things can come out of an insert
and one of them is that, which is deviation **D-24**.

| Field | When it is populated |
|-------|----------------------|
| `evicted` | Live entries removed to fit the incoming one. Section 20's vector, least recently used first |
| `displaced` | The previous value under the same key. Replaced, not evicted |
| `refused` | The incoming entry, which the budget cannot hold. Never admitted, so never evicted. `would_admit` is the condition |

**A refusal is decided before anything is evicted**, so a refusal never costs
the caller entries it still had room for. `refused` is therefore non-empty only
when `evicted` is empty, and the unit and property suites both pin it.

**A replacement releases before it evicts**, for the same reason in the other
direction: the previous value's bytes leave `used` before the eviction loop
runs, so the incoming value never competes with the value it replaces. At a full
budget that is the difference between evicting nothing and evicting a stranger,
and on the GPU tier a stranger is a texture discarded that did not need to go.
`replacing_a_live_key_at_a_full_budget_evicts_nothing` is the test. Deferring
that release until after the eviction loop leaves the accounting correct and
evicts a stranger, and it fails that test and nothing else.

The alternative, admitting an oversized entry and letting `used` exceed
`budget`, was rejected in the S11 design round. A budget that reports more bytes
in use than it permits is the defect this story exists to avoid.

**A budget of zero refuses everything, an entry of zero bytes included.** A tier
the caller gave no bytes is a tier that is off, and `0 <= 0` would otherwise let
one fill while reporting itself empty. A tier that does have a budget admits an
entry of no bytes, because the budget bounds bytes and such an entry costs none.
`would_admit` answers exactly the question `insert` asks, so the two cannot
disagree, and it is the only place the condition is written.

**The budget bounds bytes and not entries**, which is the other half of that
sentence and is worth stating because the first half invites the wrong reading.
An entry of zero bytes never makes `used` grow, so it never triggers an eviction
at any budget. `entries_of_no_bytes_never_evict_anything` fills a budget and then
adds eight zero-byte entries, and nothing leaves. **Section 20 specifies no
entry count and this crate adds none**, so that is a byte budget doing what a
byte budget does rather than a bound nobody wrote. What it depends on is
`Budgeted::bytes` reporting what an entry costs. An implementation returning
zero for something that occupies memory defeats the budget completely, which is
the rule at the top of this file seen from the other side.

`Admission` has a hand-written `Default` rather than a derived one, because
`#[derive(Default)]` bounds every type parameter and would make
`Admission::default()` unavailable to `insert`, which knows nothing about `K` or
`V`. This is the trap deviation D-08 records for the marker spaces.

## Eviction order

Least recently used first, by a monotonic `u64` tick, and **the returned
`evicted` vector is in that order too**, which F-032 needs because it is the
order eviction events reach JS in. `the_evicted_vector_is_least_recently_used_first`
is the one **deterministic** test that evicts more than one entry, and it is
there because an order no deterministic test evicts twice cannot be got wrong
anywhere a reader can see it. The property test reaches multi-eviction
routinely and asserts nothing about order.

`insert` and `get` set an entry's tick. **`contains_key`, `pressure`, `len`, `is_empty` and `would_admit`
do not**, because a telemetry reading is not a use, and a cache whose pressure
signal changed what leaves next would be a cache nobody could measure.
`ImageCache::contains` forwards to `contains_key` and does not update recency.

Finding the smallest tick is a scan of a `BTreeMap`. That is deliberate rather
than overlooked: a map and a counter is the smallest thing that is obviously
correct, and HLD section 26's rule is to measure with `bin/ocelli.sh bench`
before optimising. `benchmarks.md` is where a cache subject lands when there is
a caller to measure one against.

`alloc::collections::BTreeMap` is the map because the crate is `no_std` and
`alloc` has no `HashMap`. The `K: Ord + Clone` bound is what that map needs.

## The caches and their tiers

`CacheTier` is carried by the cache rather than by the value, because the cost
of an eviction belongs to the budget an entry was admitted against. `Lru::new`
takes it and `Pressure` reports it. **`Admission` does not carry it**, because a
caller emitting an eviction event already knows which cache it called `insert`
on, and a field repeating that would be a second place for it to be wrong.

**There is no type holding all three tiers.** Production caches are not one
`Lru` per tier. `ImageCache` and `VolumeCache` are both `CacheTier::Decoded`.
`BrickCache` is `CacheTier::Gpu`. No production cache is `CacheTier::Encoded`.

**Three value types live in this crate.** F-032 built the decoded tier's
`DecodedFrame` and its `ImageCache`. F-231 built `CommittedFrame`, the
value the wasm session caches, and `ImageCache<V>` holds either, both on
`CacheTier::Decoded`. F-036 built `Brick` and `BrickCache` on
the GPU tier, and `bytes` is the host buffer length. F-033's `Volume`
implements `Budgeted` in `ocelli-volume` and keeps a second decoded-tier
`Lru` there, so a volume cannot spend the frame budget. Encoded bytes are
the transient tier HLD section 8 drops when a frame decodes. F-031 left
`CacheTier::Encoded` as a discriminant and no production cache uses it.
GPU textures are F-040 and F-043. There is no `wgpu`
dependency here: this crate never sees a texture, only its size.

## The folder viewer, an external consumer

The folder viewer (`examples/folder-viewer`) is a consumer of `Lru` outside
this crate. One cache holds two kinds of value in an enum. One kind is the
posted Part 10 bytes. The other is one decoded frame. `ImageCache` was not
used, because a radiograph does not carry Image Position (Patient), Image
Orientation (Patient) or Pixel Spacing, and `DecodedFrame` requires an image
plane. The viewer uses `CacheTier::Decoded`, because the frames are what the
budget limits. The posted bytes share that budget until the viewer removes
them with `Lru::remove`. They are not a second cache and they are not
`CacheTier::Encoded`. No production cache in this crate uses that tier.
A compare hold, `X-Ocelli-Hold: compare-<n>` on `POST /file` or `POST
/compare-hold`, keeps an id's posted bytes in the LRU past the decode that
would retire them, until a compare of that page numbered at or after the
hold settles. They stay charged to the same budget, and
`docs/lld/dicom-ingest.md` gives the release rules.

F-203's volume worker is the second external consumer, and it lives in the
browser rather than in this process. Its residency budget is 256 MiB of
assembled volume, `VOLUME_RESIDENCY_BYTES` in
`crates/ocelli-wasm/src/volume.rs`, held in the worker's own wasm linear
memory outside the `Lru` budget above and not reported by `GET /held`. An MPR
series on the local route is therefore held twice, the volume's slices in
this `Lru` and the assembled volume in the worker's linear memory. The worker
refuses a series whose grouped planes exceed that budget before any decode
runs, `VolumeError::ResidencyExceeded`, and when a new construct would pass
the budget's sum it evicts only the residencies no other viewport holds,
least recently used first, and refuses with the table untouched when even
all of them together free too little.

For DICOMweb MPR, the displayed source owns one selected multipart snapshot
bounded at 32 MiB. The page transfers a copy on entry so a retry does not
fetch the selected instance again. Source release drops that snapshot.
Remote pending bodies share a separate aggregate 256 MiB staging cap in the
volume worker. At most two provider operations are live, including QIDO and
WADO, and a collector waits for its received body to stage before admitting
another. Successful construct drops the pending bodies. The last recipient's
cancellation discards its pending cohort without clearing local staging or
another cohort. The selected snapshot, pending encoded bytes and assembled
volume are separate bounds.

An upload is held only while it is read and decoded. The folder viewer keeps
at most four request bodies at once. That four is the coefficient of `S_max`
in the resident set formula. Decode runs on two threads. That two is `P` in
the same formula. Both limits are those constants on every host. Every
preview decodes there, a preview that carries the file's bytes included, and
a decode permit ends with its decode, so a client that stops reading holds
no permit. A request body is freed on the thread that allocated it. A
decoded frame's sample buffer that leaves the cache is parked on a free list
keyed by its exact byte length when cached bytes plus free bytes still fit
the budget, and is freed otherwise. The free list is inside the 256 MiB
budget, with the cached files and frames, and the cache evicts to make room
for either. A decode takes a parked buffer of its length when there is one.
When no free buffer has the length and a held file's frame does not fit
beside the cached and free bytes, its decode takes the samples of the least
recently used cached frame of that length only when no reply is still
reading that frame, and allocates otherwise, so the free list is often empty
under a steady scroll. A preview that carries the file's bytes never evicts
and never takes a cached frame's samples, because its frame is not stored. A
buffer handed out is owned by that decode. Its old bytes are overwritten
before they are read. `GET /held` reports `free`, the bytes of sample buffers
on the free list, beside `used`.

F-227's series window pools are a named term of the same bound. Each
`/series-window` round reserves one `AutoWindowPool` of at most 2^20
`f32` values, 4 MiB, when it starts and holds it until it ends, outside
`OCELLI_CACHE_MIB` and not reported by `GET /held`. At most `P` rounds run at
once through `Viewer::acquire_round`, and a round beyond them waits for one to
end. Four rounds asked for at once held 8,388,608 bytes of pool, measured.
F-277 adds the per-image decodes to the term. A monochrome file that stores no
Window Center and Width computes its own automatic window in one pool of at
most 4 MiB too, one per decode, and a decode runs on one of the `P` workers,
so series rounds and per-image decodes together hold at most `2 * P` pools of
at most 4 MiB at once. The resident bound is therefore `B + 4 S_max +
P (2 S_max + 5 N_max) + 2 * P * 4 MiB + 16 MiB`. The operator kept F-216's
total, 528,194,192 bytes at its named budget, on 2026-11-07, and answered
F-277's open question on 2026-11-14 by keeping the total and widening the pool
term. The calculation uses 16 MiB for the binary, thread stacks and
allocator slack, down from 24 MiB in F-227. AC10 checks the total over
the named workload. The F-247 controlled after run, reused for AC10,
measured 473,415,680 bytes against the unchanged 528,194,192-byte resident
bound on the F-216 host class. [Benchmarks](benchmarks.md) records the
workload and the bound calculation. At the named
radiograph the widening and the dropped constant cancel, so the bound's figure
stays 259,758,560 bytes.
`viewer.resident_memory` opens the
`pet_no_window` workload, so the run includes three series window rounds.

One more pool sits outside the budget. A multiframe in which any frame's
window comes from a per-frame functional group keeps every frame's inspect
reply in `CacheState::kept`, so `POST /inspect` by id answers a frame's window
list after `take_encoded_if_ready` drops the posted bytes. `inspect_post`
parses the file once per `POST /file`, on a decode worker for the process
server and in place otherwise, and takes both the scan reply and the kept set
from one `InspectParts`. That projects the metadata and builds the
frame-independent fields and the plane list once, from the parsed data set, so
every transfer syntax keeps the replies the same way. `kept_replies` then
builds only each frame's spacing, edge and window fields per frame, so a post
is linear in the frame count. `KeptReplies` keeps the shared parts once beside
those per-frame fields, and the pool is charged at `KeptReplies::bytes`, the
heap bytes its strings and frame list own. No other file keeps anything.
The pool is not in the LRU and stays under `KEPT_INSPECT_CAP`, 16 MiB across
every id. A set that would pass the cap after `sweep_kept` drops the ids
holding nothing is not kept, and that id's `/inspect` by id is then 410 once
its bytes are gone. `forget_ids` drops an id's replies, and `kept_reply`
drops those of an id the cache has evicted when it is asked for, so
`/inspect` by id and `/preview` by id agree that it is gone. `GET /held`
reports the pool as `kept`.

Every grey byte the folder viewer holds counts against one fixed cap of
17,400,000 bytes, which is the resident bound's grey term `P * N_max`, with
`N_max` the 3000 by 2900 frame the bound is stated for. A reply's grey counts,
by capacity, from the moment its render is admitted until it is written. Each
decode thread keeps at most one written grey to render into next, and that
grey counts for as long as it is kept. A decode thread frees the grey it kept while any preview waits for room, and
before it renders a grey less than half that size. A written reply's grey is
freed rather than kept while a preview waits. A frame of more than 17,400,000
pixels, whose grey alone is over the cap, draws alone. Its grey is admitted
only when the gate holds no other grey, and while it is held no other grey is
admitted, so grey bytes stay within the larger of the cap and that one frame.
Its decode thread frees that grey after the write and never keeps it, and a
refused render of that size leaves no buffer behind. Previews that wait for
room are served in the order they first waited. A preview takes its place in
one queue when its render is first refused for room. A waiting preview is
admitted only at the head of that queue and only when its grey fits. A preview
that fits is admitted at once only when the queue is empty, so it cannot pass
one that waited first. A preview that already holds room still renders and is
never queued. Every way out of the wait, admission, the deadline and a client
gone, leaves the queue and wakes the next waiter. No frame is refused for its
size below the preview library's `MAX_PIXELS` of 67,108,864. The resident
bound is stated for frames within the design size. A frame over the design
size can raise resident memory above that bound. Measured on the release
binary with a synthetic 4740 by 5928 frame, the preview answered 200 with
28,098,720 grey bytes in 49.8 ms decoded and 25.5 ms cached. A smaller preview
waited while that grey was held and was served 3.8 ms after it was released.
Two such previews read together peaked at 28,098,720 grey bytes, one frame.
With two clients previewing two such frames in a loop and reading every reply,
twenty 512 by 512 previews sent among them all answered 200, the slowest in
42.0 ms. A preview whose grey does not fit waits for room for up to the 60
second write timeout, and answers 503 busy if none comes. A waiting preview
holds no decode permit. A held frame it decoded is in the cache before it
waits. A whole reply must be written within the write timeout, and each send
is given at most 16 KiB and only the time left, because a send that keeps
moving bytes keeps its own socket timeout alive. `GET /held` reports `grey`,
every grey byte under the cap, and `grey_replies`, the part held by replies
not yet written.

F-246's display requests are admitted through this same gate by the drawn
target's byte length, not the source's, and the native process keeps no cache
of display replies. The page's reply identity is its `cacheKey`: the file's
serial, the frame, the window word, which takes the chosen override window
first, else the active preset, else `colour` for a colour image, and the
file's window key and series header otherwise, the invert flag, the
presentation-mask toggle, and, for
a view that derives one display request, the committed or trialled
interpolation mode and the unrotated target extent as `mode@WxH`. A
source-size reply, a waveform, a video and a remote cell derive no display
request and keep the empty tail word, so those keys are unchanged from their
pre-F-246 shape.

A page that abandons a request closes its connection, which releases its grey
at once, within a millisecond when measured. A client that keeps a connection
open without reading holds its grey until the write timeout, measured at 60.0
seconds. When such clients fill the cap, other previews wait up to the write
timeout and then answer 503 busy. Measured with twenty such clients, five of
six later previews answered 503 busy at 60.0 seconds and one was served at
58.95 seconds, when a stalled write timed out. While body-form previews wait,
a file post can wait as long, because each of up to four waiting previews
keeps its request body slot. Measured with four waiting, a file post waited
58.99 seconds.

F-257 schedules at most six browser file uploads for a folder generation.
The native service admits four request bodies and retains its existing two
decode workers and 256 MiB cache. An admitted file reads through a 32 KiB
buffer limited to its declared remaining length. A successful file inspection
uses a vectored write for the response header and body when they together fit
within 16 KiB. Partial writes retry under the same total response deadline.
An old upload that completes after folder replacement yields its file ID to
the forget path. The new folder alone can publish its series and canvas.

The folder viewer forgets a folder the page has left. `POST /forget` takes
held ids, one `<generation>.<serial>` per line, LF separated, at most 65,536
lines and 4 MiB. Every line is parsed with `FileId::parse` before anything is
removed, so one line that is not an id forgets nothing and answers `400` with
`X-Ocelli-Error: forget`, and an `X-Ocelli-File` header answers `400 header`.
For each id `Viewer::forget` removes `HeldKey::File(id)` with `Lru::remove`
and every `HeldKey::Frame(id, n)` with one `Lru::remove_range`, which is
contiguous because `HeldKey` orders by id before frame. Each frame leaves
through `forget_frame` and `reclaim_held`, the bookkeeping eviction uses, so
the frame order, the counts and the free list are as if the id had never been
held. The reply counts `files`, `frames`, the admitted `bytes` and `unknown`,
the ids that held nothing, which include another generation's ids and a
repeat. This is the only forget path. The test-only `forget_file` it replaced
is gone.

When the page marks a file changed, the pooled series window the series was
drawn at stays for the open, the changed file never recomputes it and never
contributes bytes to it, a series-window reply that would carry the refused
file's old bytes is discarded and the pool asked again without the file, and
the window reflects the files as read during this open, so it may differ
from a reopen, where opening the folder again computes it again.

A forget wins against a decode already in flight. `preview_source` counts
each decode it hands posted bytes to in `in_flight`, and a forget of an id
with a non-zero count adds it to `doomed`. `store_frame_with` stores nothing
for a doomed id and returns the frame to its own request. That request is
answered with the frame, except on the decode workers when its render had
to wait for grey room. Then nothing was stored, so the round after the wait
finds the id gone and answers 410 Gone, as F-216 does for any file forgotten
during that wait, or 503 if the wait itself runs out. Each decode's place in the count is a `Flight` that the
route keeps until after its store, on the direct path, the decode workers
and `/value`, `/measure`, `/region` and `/histogram`, and the last one out for an id takes it out of
both sets. A flight lasts from the lookup that hands out the posted bytes until
after the store, and on the decode workers through the grey wait that
follows it, so both sets are bounded by the requests in flight, which F-216 caps
at 32 connections.

The page forgets. Every open, a folder or the synthetic study, sends the
previous open's ids with `fetch` and replaces the set of files the page may
post, so `ensureFile` refuses a file of an open the page has left and a late
`410` for it does not post it again. An id that arrives after another open
began is forgotten at once.

Leaving the page forgets by page rather than by id. Each page load makes a
random token of 32 lowercase hex digits, and a page the browser restores
from its back/forward cache makes a new one, so the reopened video manager's
issue marks start under a token the server has never seen. The page sends
the token as `X-Ocelli-Page` with every `/file` post, and `CacheState` records it beside the id. On `pagehide`
the page sends one beacon whose body is `page <token>`, and
`Viewer::forget_page` forgets every id recorded under that token through the
same `forget_ids` as `/forget` by id, so a doomed decode and the counts are
kept one way and another page's files are untouched. A malformed token is
`400 forget` and an unknown one forgets nothing. A list of ids would not do:
Chromium allows 64 KiB of beacons in flight at once, over all of them rather
than each, and measured two beacons of 1,700 ids, 35,699 bytes each, returned
true and then false. Eviction does not touch the token record, so
`sweep_pages` drops the ids that hold nothing once the record passes 4,096
and twice the entries held. A forget that fails is not retried, and the
budget and the 16 MiB reply pool still bound what the process holds.

The folder viewer binary uses mimalloc as its global allocator. The pin is
exact in the workspace manifest and the crate keeps its default features.
No other crate names it.

## The decoded tier and its events, F-032

`ImageCache::insert` converts the `Admission` into `CacheEvents`, displaced
first because `Lru` releases the previous value before eviction begins, then
the evictions in least recently used order. `release_series` adds `Released`.
**The four variants are never collapsed.** F-224 adds the content id an
insert carries and the validity check in `get`. See Frame identity below.

`CacheEvent::encode` writes the event into section 17.3's `RingEvent`: kind
1, 2 and 3 for evicted, displaced and refused and kind 7 for a released
series, `viewport` as `u32::MAX` because an eviction belongs to no viewport
and zero is a valid viewport id, and a payload that is little-endian with
the last eight bytes reserved and zero. Kinds 1, 2 and 3 carry the series
as `u64`, the instance and the frame as `u32` and the bytes as `u64`. Kind
7 carries the series as `u64`, `frames` as `u32`, a zero `u32` where the
frame sits, and the bytes as `u64`, so every kind `encode` writes keeps
`bytes` at offset 16. The numbers are the wire contract until F-103 decides whether event
kinds get a registry, so a test pins each one.

**This crate still does not own a ring and still does not reach JavaScript.**
F-101's `EventRing` lives in `ocelli-viewport` and reuses this `RingEvent`
layout. Kind 6 is Presented. Kinds 1 to 5 are unchanged and kind 7 is a
release. This story stops at
the tested encoding, which the
S12 design round decided for F-032 and F-034 together, and `CacheEvents`
wraps a `Vec` that allocates on the insert path as `Lru::insert` does. One
insert can produce many events when it evicts many entries, and none are
dropped to fit a fixed capacity.

## Decode-to-render handoff, F-035

`HandoffMeta` sits beside `FrameKey`. `key` returns that identity. The fields
are `series`, `instance`, `frame` and `bytes`. `bytes` is the sample length
the transferred buffer must match. There is no sample field and no heap.

`#[repr(C)]` lays the fields out with `series` at 0, `instance` at 8, `frame`
at 12 and `bytes` at 16. `SeriesId` is `#[repr(transparent)]` so the series
field is one `u64` in that layout. The wire image is 24 bytes, little-endian,
through `to_le_bytes` and `from_le_bytes`. Little-endian is the section 17.1
wire rule, not the host's endianness.

`check_buffer` returns `HandoffError::Length` when `buffer.len()` is not
`bytes`. It copies nothing. A length that matches is accepted, and zero
matches only an empty buffer. A `bytes` value that does not fit in `usize`
disagrees with every buffer.

The shell side of the same hop is `packages/core/src/bulk.ts`, which is one
of the two files allowed to view wasm linear memory. F-101's `Session` in
`ocelli-wasm` is the live owner of one outstanding allocation. A commit
releases that allocation on success and on refusal.

## Frame identity, F-224

A held frame carries the identity of the bytes it was decoded from.
`ContentId` is FNV-1a 64 over the length-prefixed SOP Instance UID, the
transfer syntax UID and the encoded bytes, in that order, each length a
little-endian `u64`. The UID is in the input because WADO-RS frame retrieval
returns pixel bytes with no UID in them, and the transfer syntax because the
same bytes decode differently under two syntaxes. The length prefixes make
the field boundaries unambiguous. The prime is odd, so every fold step is a
bijection of `u64` and a change confined to one byte position always changes
the value. The draft's reference vectors are pinned over the private fold in
`image.rs`, because `ContentId::of` always adds the prefixes, and the empty
input of three zero lengths is 24 zero bytes hashing to 0x81d23fd7003c2305.

`ImageCache::insert` takes the content id beside the key. The `Lru`'s value
is a private `HeldValue<V>` of that id and the value, and its
`Budgeted::bytes` is the value's own byte count, so admitted sizes and every
event payload are what they were. `FrameKey`, `HandoffMeta` and the encoded
event are unchanged.

`ImageCache::get` takes a `FrameSource` of the content id, the
`StoredPixelDescription` and the `ImagePlane` the caller now holds, and
answers `FrameLookup`. The description and the plane are compared exactly,
not hashed, because a re-process can correct Pixel Spacing or Image Position
and keep both the UID and the pixel bytes. A hit is the frame itself and
makes it the most recently used. A frame held under the key from other bytes
or other metadata is removed and reported as `Stale` with the sample length
it was admitted at, so a caller can count what left. The removal is explicit
and emits no event, and it is not an `Admission`, so `TierCounters` has
nothing to record and cannot count it as an eviction. A second identical
stale lookup is a miss, so the slot holds at most one version.

What the decoded tier cannot know: a lookup by slot without fresh bytes or a
fresh validator cannot detect that the source changed. The decoded tier
saves a decode, never a fetch. Freshness of the fetch is the transport's
job, which is `docs/lld/dicomweb.md`'s cache mode. A re-process that changes
neither the UID, the transfer syntax, the encoded bytes, the description nor
the plane produces the same frame and is not stale.

## The session's decoded tier, F-231

`ImageCache<V: Budgeted = DecodedFrame>` is generic over its value, and the
insert, `set_budget`, `release_series`, `contains`, `remove`, `pressure`
and `len` are shared. The stale rule is one private `lookup` taking a match
predicate. `ImageCache<DecodedFrame>::get` presents F-224's `FrameSource`.
`ImageCache<CommittedFrame>::get` presents a `CommittedSource`, the content
id with the `columns` and `rows` the commit named, and compares all three
exactly. `ImageCache<CommittedFrame>::peek` answers the same question
without a use: it returns the entry only when the same content id and both
axes match, moves no recency and removes no mismatch. `get` and `peek` share
the one `committed_answers` predicate, and `is_resident` reads through
`peek`. `FrameLookup<'a, V>` carries the value type and its three variants
are unchanged. `set_budget` moves the budget and returns the evictions only,
least recently used first, because F-034's order puts the budget-changed
event after them and the caller writes that event.

`CommittedFrame` is columns, rows, a `CompactSamples` handle and, once accepted,
the frame's presentation mask, one `Rc` holding shared with the session
and the raster, and its VOI LUT table, an `Rc` the entry owns. The handle is
`CompactSamples::Full`, the original `Vec<Stored>` byte for byte, or
`CompactSamples::U16`, one `u16` word per sample for a frame whose every
sample is an exact unsigned integer in `0..=65535`. A clone of the handle is a
reference-count bump, not a sample copy. The session receives no
`StoredPixelDescription` and no `ImagePlane`, and building a `DecodedFrame` would
mean fabricating a geometry. Its `bytes` is the sample count times
`size_of::<Stored>()`, 4, plus the mask's and the table's own holdings, saturating
at `usize::MAX`, so a 512 by 512 monochrome frame with neither is 1,048,576 bytes,
and a u16 frame is charged the same 4 bytes per sample. That is
why this crate depends on `ocelli-core`, which `ocelli-pixel` already did.

`crates/ocelli-wasm/src/session.rs` holds one `ImageCache<CommittedFrame<CompactSamples>>`
in the session of the render worker's instance, decision D5 unchanged.
**The budget is the caller's and the default is 0, which is off.** With a
budget of 0 a commit inserts nothing and pushes no cache event, so a caller
that never sets one commits as before. `commit_cached_frame` fills it,
which is `commit_selected_frame` plus a content id, keyed by the stack's
`FrameKey` at the committed index, and `commit_cached_frame_u16` does the same
from a u16 wire without materialising an f32 plane, F-325. `cache_frame` and
`cache_frame_u16` fill it with a prefetched frame that is not displayed. A
`cache_frame` or `cache_frame_u16` whose content id and both axes match the
resident entry under its key keeps that entry's mask and table, so the charge
and the state a resident show restores are unchanged, F-324. A full commit
carries nothing over. A commit with no content id is displayed and not cached.
A commit of either form whose length is not one or three samples per pixel is
refused `Shape` before anything is displayed and caches nothing. A `configure_stack` clears the displayed frame
and keeps the cache, and the epoch gates every query and show, so a stale
epoch answers 0.

**Residency is a query that is not a use.** `is_resident` reads through
`Lru::peek`, which moves no tick, and removes nothing on a mismatch.
`show_resident` is the use. It refuses any index but the viewport's
selected one with the `Selection` refusal and draws nothing, a hit adopts the
entry's shared `CompactSamples` handle with generation 0 and copies no sample,
a mismatch is F-224's stale removal and leaves the display as it was, and a
miss changes nothing. **The displayed frame is outside the budget.** The
displayed handle owns its samples, so a later eviction or a replacement under
the key cannot change what the session draws. The CPU raster's monochrome
route reads that handle directly, and the colour routes materialise a u16
handle once. The `Lru` has no pin. A resident show and a cold u16 commit
share the entry's handle, so a frame both displayed and cached that way
costs no extra sample bytes outside the budget. An f32 commit keeps its own
plane of 4 bytes per sample outside the budget beside the entry it caches. The handle is a reference-count
bump, and a full handle answers a decoded-plane read from its shared slice. For
a u16 handle, the first reader that asks for the decoded plane materialises one
`Vec<Stored>` of 4 bytes per sample outside it. A release that removes its
cached copy leaves it on screen.

**One frame can be released, F-302.** `release_frame(series, instance,
frame)` removes the entry under that `FrameKey` through `ImageCache::remove`
and returns 1 when it was held and 0 when it was not, so a repeat changes
nothing. It emits no `Released` event, since the release is the caller's
own act, and ends in the band comparison below. The displayed frame stays,
by the rule above. A stack view's render worker calls it with the key the
view installed, and its `release` message calls `release_series` for every
series of every stack it installed, so a view releases what it cached
without blanking its canvas.

Each insert's events are pushed in the order `ImageCache` returned them,
then the session compares the pressure band with the last one it reported
and pushes one `cache.pressure` on a crossing. A release, a budget change
and a stale removal end in the same comparison. A pressure reading's
`evicted`, `evicted_bytes` and `refused` are F-034's `TierCounters`, the
counts since the previous reading, which the reading takes. A displaced
frame, a released series and a stale removal are none of the three.
`docs/lld/events.md` has the order of each call.

## The volume cache, F-033

`Volume::bytes` is the length of its one contiguous store. `VolumeCache` is
`Lru<VolumeKey, Volume>` constructed on `CacheTier::Decoded` with the budget
the caller passed, and it exposes `insert`, `get`, `remove` and `pressure`
without adding a second eviction policy. The grouping, the projected spacing
and the refusals live in `docs/lld/volumes.md`. This crate still holds no
volume type and still does not read a voxel.

## Pressure bands and budget controls, F-034

`Pressure::band` places a reading in `Low`, `Elevated` or `Critical`. The
edges are half and nine tenths of that tier's own budget, compared as
`used * 2` against `budget` and `used * 10` against `budget * 9`, in `u128`.
A budget of zero is `Low` when it holds nothing and `Critical` when it holds
bytes. `PressureBand::crossing` returns one `TelemetryEvent::Pressure` when
the band has changed and nothing when it has not. The caller keeps the last
reported band.

`TierCounters` folds `Admission` between readings. An eviction counts, a
refusal counts, and a displacement counts as neither. The counts saturate.
`evicted_bytes` sums `Budgeted::bytes` of the evicted values.

`Lru::set_budget` evicts least recently used first until `used` fits the new
budget. A budget of zero empties the tier, zero-byte entries included.
Growing, and setting the budget the tier already has, evict nothing. The
caller emits the returned evictions first and a `BudgetChanged`
event after them.

Both events encode into the same 48-byte `RingEvent` F-032 defined. Pressure
is kind 4 and a budget change is kind 5, `viewport` is `u32::MAX`, and the
payload is little-endian. A pressure event does not carry `evicted_bytes`.
No ring is built and nothing reaches JavaScript, which remains F-101.

`budget`, `pressure`, `len` and `band` do not move the use tick. A reading
is still not a use.

## Brick addressing and residency, F-036

A brick of a level above 0 is the same `BrickKey` with its `level` set, in the
same `BrickCache`. There is no second cache per level.

`BrickGrid::new` is the only place the edge is chosen. Eight-bit samples take
128. Sixteen-bit samples and four-byte floats take 64. The grid is a ceiling
division on each axis. A brick coordinate is a floor division. An edge brick
keeps its true extent, and `Brick::bytes` is the buffer length, so a partial
brick does not report a full cube.

`byte_offset` is section 19's layout, `((z * dims[1] + y) * dims[0] + x) *
bytes_per_voxel`. Each product is a checked `u64`, then narrowed once. A
product that does not fit in `u64`, or an address that does not fit in
`usize`, is `BrickError`, never a wrapped index and never a panic. `index_of`
is the same order at brick scale, x fastest, then y, then z.

`BrickCache` is one `Lru` on `CacheTier::Gpu`. `missing` lists absent keys in
`index_of` order and does not touch recency. `is_resident` is that list being
empty for a grid that has at least one brick. There is no whole-volume path
and no size threshold. `Admission` from `insert` is returned to the caller.
This story emits no eviction event.

`Volume::brick_grid` in `ocelli-volume` converts that crate's `VoxelKind` and
calls `BrickGrid::new`. The volume does not keep a second decomposition.

`Brick` carries `BrickSample`: `U8`, `I16`, `U16` and `F32`. `I16` and `U16`
share `BrickWidth::SixteenBit` and a two-byte width. They do not share an
upload format. `F32` is four bytes and uses the edge of 64. `Brick::cut`
copies the volume rows and stores the sample the caller passed.

`BrickCache` still holds host bytes. A successful upload in `ocelli-render`
takes the brick by value and the caller drops it, so those bytes are not
also counted in this cache. A refused upload returns the brick and the
caller may insert it. This crate still links no wgpu.

## GPU ray residency

`AtlasFormat::chunk_footprint` counts full padded atlas cells and four
bytes per entry in the selected level's complete indirection grid. The
estimate excludes speculative cells and reserves. Only the regular
admission path can decide whether a proposal fits the device budget.

F-122's `Residency` accounts for the physical atlas cells, indirection
storage, staging reserve and still-retiring banks under one graph budget.
The folder viewer configures 256 MiB by default. A brick's true extent
controls upload but the admitted padded atlas cell sets its GPU charge.
Only unpinned capacity can be reclaimed. Mandatory demand takes eligible
speculative cells first, then the least recently used cell, breaking ties
by brick key. A release becomes reusable after retirement.

The graph pins accepted and staging binds independently. A Depth
prefetch uses spare slots and is tracked by the requesting ray row.
Sharing a speculative cell makes it reusable by both rows. Reversing
direction releases the requesting row's speculative interest and keeps
a cell another row still expects. An accepted bind removes speculation
and promotes the cell to mandatory residency.

## Segmentation overlay leases

The native acquired and worker MPR paths each account for an overlay
lease under a 64 MiB cap. Encoded input, borrowed index and scratch,
normalized geometry and staged GPU resources are accounted at their
owners. A replacement shares the budget with the current overlay.
The accepted selection remains live through a refusal. GPU buffers
still in use retain their charge until queue retirement. A remote
overlay charges the staged multipart allocation before normalization and
uses its admitted Part 10 byte range directly.

## Temporal residency

A brick key addresses a logical volume, timepoint, level and spatial brick. Separate times occupy distinct cells in the same atlas. A viewport pins the committed keys while a candidate binds. Timepoint retirement releases its unpinned cells through the existing retirement rule.

## Allocation, and the render loop

HLD section 20's first bullet forbids allocation in the render loop, and its own
`insert` signature returns a `Vec`. Those are compatible because **`insert` is
not a render-loop call.** Insertion happens on the decode and upload paths, and
the render loop's cache interaction is `get`.

**`insert`, `set_budget` and `remove_range` are the methods on `Lru` that
allocate.** A shrink allocates when it pushes an eviction. A grow and a
repeated budget push nothing. `remove_range` builds the key collection and
the pairs it returns, which is why it is a release call and not a
render-loop call. The remaining methods do not build a `Vec`.

**`insert` can allocate**, and the doc comment on it says so, because the
sentence a later story needs is the one that stops it calling this per frame.
The returned `Admission` is not the reason: an insert that evicts nothing pushes
nothing, and `Vec::new` does not allocate until something is pushed into it. The
map is. It takes a node at a time rather than one per entry, so the cost is
irregular rather than absent.

Measured with a counting global allocator during the F-031 review, over forty
consecutive non-evicting inserts into one cache: thirty-four allocated nothing,
five allocated once, and one allocated twice, at a node split. **That split is
not a constant.** Ascending and descending key orders both reproduce it, and the
scattered order `(i * 37) % 101` measured thirty-five, four and one. The scattered order `(i * 3) % 41`
measured thirty-six, three and one, so the number to carry away
is that an insert's allocation count is neither always zero nor always one.

An insert that evicts allocated once more, for the `Vec` push, and **an
eviction also clones the victim's key**, which costs another allocation when the
key owns memory. That was measured at one with a `u32` key and two with a
`String` key. The clone is what ends the scan's borrow of the map before the
removal, and it is why `K: Clone` is on the type.

**Every other method that existed for that measurement returned zero**, `get`
and `remove` on a hit and on a miss alike, and so did an insert that was
refused. `set_budget` was not in that run. A shrink that evicts pays for the
same two things an evicting insert pays for, the `Vec` push and the clone of
the victim key. A grow pushes nothing and clones nothing.

## Tiers A, B and C

Brick addressing is full on A, B and C. It is host arithmetic, and the crate
still creates no device and holds no shader. Tier B's 256 texture floor holds
a 128 edge, and a longer volume axis is more bricks. Tier C runs the same
code. The GPU tier of this cache holds host bricks. A texture is not one of
its values. Encoded bytes are not in this crate. A tier C session's decoded
tier matches a tier A session's.

## Load profile

`profile_load` reports the three pressures for one synthetic load. It does
not allocate the volume and it does not read patient bytes. Decoded bytes
are the product of columns, rows, slices, times, samples and bytes per
sample. `times` is at least 1. Samples are 1 or 3. Bytes per sample are 1
or 2. A zero dimension or a product that does not fit in `usize` returns
nothing. A 65536 by 65536 frame is 4294967296 bytes. It fits a 64-bit
address and does not fit a 32-bit address. Encoded used is 0. GPU bytes
are the caller figure. A figure above its budget leaves GPU used at 0.
Tier C with a non-zero GPU figure returns nothing. Tier C with zero
reports GPU used 0. Admission is `admits` in `lru.rs`, shared with
`Lru::would_admit`. A zero budget admits nothing. A byte count equal to
the budget is admitted.

## What is not here

No staging-buffer pool, which is section 20's fourth bullet and belongs to the
upload path. No `bytemuck::cast_slice`, which is section 20's third bullet.
No prefetch and no indirection texture. Frustum and level selection live
in `ocelli-volume`, F-120. This crate
still does not upload a texture.
