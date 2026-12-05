# F-203 slice C1 pass 3 and slice C2a pass 1

Commit 1d158315 on b3966c24, reviewed as `git show 1d158315` in
`ocelli-wt/f203c`. Part (a) is the fix round for
`.claude/reviews/F-203-sliceC1-pass-2.md`. Part (b) is slice C2a, the
host-compiled half of `crates/ocelli-wasm/src/volume.rs`. Review only,
nothing fixed. Every mutation was restored with `git checkout`. Scratch
work lived in my own scratchpad subdirectory `rev-203c1p3`.

## Part (a), slice C1 pass 3

### Pass 2 findings

**S1, closed.** `pins.volume-bindings-absent` and
`test_volume_bindings_absence_is_refused_by_name` both drive the volume
sentence. With the condition changed to `if not emitted.is_file() and name
== "never":` the unit test errors with the FileNotFoundError and the probe
goes red ("nothing in the output contains 'volume pack did not emit
bindings'"). With the append replaced by `pass`, the unit test fails and the
probe goes red again. The probe's match is the volume sentence alone, not the
shared "did not emit bindings" substring.

**N1, open.** The coordinator ruled that the bindings check runs before every
early return, for volume and video alike. It runs before the absent-record
return only. See D1 and D2 below.

**N2, closed.** The `pins.volume-budget-unmeasured` note now says the probe
drives the marker alone and names the unit test that covers the missing-bytes
disjunct.

**N3, closed.** The unused `import pin_and_size_check as pins` is gone from
`_healthy_volume_package`. Every probe that builds on it passes alone.

### Defect

**D1. `scripts/pin_and_size_check.py:705-709` and `:713`, and `:995` on the video side. The bindings refusal is dropped by two of the three early returns.**
The unmeasured return is a list literal closed on line 708. The `+ bindings`
on line 709 is a separate expression statement after a `return`, so it is
unreachable and the bindings problems never join that answer. The tolerance
returns at `:713` (volume) and `:995` (video) were not touched and return a
single sentence. I measured this in a sandbox subclass of the `WasmPaths`
fixture, never against the real tree. With `previewCpuCanvasResize` planted in
the pkg-volume d.ts:
- absent record: both refusals print. This is the only path the fix covers.
- record `{"unmeasured": true, "bytes": 1, ...}`: only "is unmeasured" prints.
- record with tolerance 0.10: only "volume size tolerance is 0.1" prints.
- video record with tolerance 0.10 and the d.ts deleted: only "video size
  tolerance is 0.1" prints.
The comment at `:690-694` claims "a missing or unmeasured record cannot hide a
leaking module", and that is false for the unmeasured case. No test covers
the unmeasured or tolerance returns joined with a bindings problem, so the
dead line passes the suite. Line 701 also has the next comment glued onto the
`json.loads` line, which is how the edit lost its shape. Fix: write each
early return as `return [...] + bindings` in one expression, including both
tolerance returns. Add one unit test per early return that plants the
render-only binding (volume) or deletes a d.ts (video) and asserts both
sentences. Put the comment back on its own line.

**D2. `scripts/pin_and_size_check.py:1094-1145` and `:1023`. `--accept-volume` and `--accept-video` write a record for a pack whose bindings leak or are missing.**
The fix round's comment (`:693-694`) says "--accept-volume's record checks are
never the only answer a leaking pack gets". `accept_volume_budget` never
calls `check_volume_exports`, and `main` runs only `check_wasm_paths` before
the write. Measured in the sandbox: with the render-only binding planted and
no record, `main(["--accept-volume"])` exits 0, prints "re-baselined", and
writes `wasm-volume-size.json`. With the video d.ts deleted,
`--accept-video` also exits 0 and writes. The record's `artifact_sha256` then
certifies a module that carries the binding the cfg arm exists to keep out.
The next `--with-size` goes red, so no green gate is lost. But the accept
path the ruling and the comment both name does not refuse before recording.
Fix: in `main`, run `check_volume_exports(VOLUME_PKG)` (and
`check_video_exports(VIDEO_PKG)`) beside the path scan, before the accept
writes, and skip the write when they report problems, in the shape the path
scan already uses. Add one test per accept flag asserting exit 1 and the
record bytes unchanged.

### Smell

None.

### Nitpick

None beyond the glued comment folded into D1.

## Part (b), slice C2a pass 1

### Geometry and voxel placement, hand-recomputed

- **Slice order (PS3.3 C.7.6.2.1.1).** IOP `1\0\0\0\1\0`, so the normal
  row x column is (0,0,1). In AC4 the arrival IPP z values are 20, 10 and 0,
  so they project to 20, 10 and 0. Sorted ascending, the arrival order is
  2, 1, 0, the origin is (0,0,0), and sorted slice 0 holds arrival 2's pixels
  [10..15]. The test asserts `order == [2,1,0]` and `slice(0) ==
  [10,11,12,13,14,15]`. Mutation M1, placing at the arrival index, turns
  `a_reversed_arrival_still_places_slice_zero_first` red.
- **PixelSpacing (Table C.7-10, C.7.6.2.1.1).** The first value is the
  spacing between adjacent rows and the second is the spacing between adjacent
  columns. `0.8\1.6` therefore gives x (along a row, between columns) 1.6 and
  y (between rows) 0.8. The slices are 10.0 apart from the projected IPP gaps,
  not the planted (0018,0088) 5.0. Dims are [columns 3, rows 2, slices 3].
  The test asserts spacing [1.6, 0.8, 10.0] and dims [3,2,3]. Mutation M2,
  passing `[spacing[1], spacing[0]]` to `frame_plane`, turns the AC3 test red.
- **Residency size from Bits Allocated (C.7.6.3).** `group_planes` takes the
  voxel kind from Bits Allocated and Pixel Representation through `describe`
  (`crates/ocelli-volume/src/lib.rs:1276-1289`). 8192 x 8192 = 67,108,864,
  x 2 bytes = 134,217,728, x 3 slices = 402,653,184. That is over
  268,435,456 = 256 MiB and under twice it. The staged Pixel Data is 2 bytes,
  so reaching decode would answer code 19, and the test proves the refusal is
  header-only. Mutations M3 (drop the bytes-per-voxel factor in
  `group_planes`) and M11 (budget `u64::MAX`) both turn the test red.
- **Signed samples (C.7.6.3).** The implementation is correct. In a
  temporary probe test, since removed, 16-bit signed stored [-1000, 1000, -1,
  0, 32767, -32768] became the LE bytes [24,252, 232,3, 255,255, 0,0,
  255,127, 0,128], each checked by hand. Bits Stored 12, High Bit 11, signed
  words [0x0FFF, 0x0800, 0xF7FF, 0x0001, 0x1000, 0x07FF] became [-1, -2048,
  2047, 1, 0, 2047], which is a mask to 12 bits and then sign extension from
  bit 11. No committed test asserts any of this. See D3.
- **The modality conversion (C.11.1, AC7, pass 5 ruling).** The volume holds
  stored values and the worker applies no transform, which is what AC7 and the
  "one owner" ruling require. The host is never the owner. This is unpinned,
  see S1.

### Defect

**D1. `crates/ocelli-wasm/src/volume.rs:318` and `:339-421`. The staged set is never dropped, and re-staging an index duplicates it, so a series key can never be re-staged.**
Plan row 1064 says "A later stage of the same index replaces the slot" and
"The staged slots drop after a successful construct of their series".
`stage` pushes onto the set and never replaces. `construct` never removes the
set, whether it succeeds or refuses. Measured with a temporary test, since
removed: stage two slices, construct, release the only hold, re-stage the
same two indices, construct. The answer is 0 with refusal code 1,
RepeatedIndex. Every flow in the plan that re-stages on the same key then
refuses permanently: the evicted cell that "re-stages and re-constructs", a
retry after a refusal (AC16's "a retry after a transient refusal draws"), and
re-entry after the last release. The staged bytes also stay resident beside
the volume for the worker's lifetime, on every series, which the residency
budget does not count. Fix: drop the series' staged set after a successful
construct, and make a stage of an index already in the set replace that
slot, the decode precedent row 1064 cites. The plan also says a repeated index
"in one construct request" refuses before any parse. Under replace semantics
the staged set cannot hold a repeat, so `RepeatedIndex` and its test lose
their trigger. The coordinator needs to rule how those two plan sentences
coexist before the fix lands.

**D2. `crates/ocelli-wasm/src/volume.rs:30-33` and `:371-373`. Encapsulated Pixel Data is refused instead of decoded, and the plan does not allow that limit.**
The plan's `volume_construct` "parses, decodes, converts, groups and
constructs" (`F-203-design.md:498`). The feature carries `dep:ocelli-codec`
with `ocelli-codec/image`, described as "the decode-worker's exact codec
edge" (`:324-326`, `crates/ocelli-wasm/Cargo.toml` `volume-worker`), and the
only use for that edge is compressed decode. No lead ruling, AC or
state-table row names a native-only limit. The module doc's deferral ("lands
with the corpus-backed decode fixtures") names no slice, and the C2b list two
paragraphs above it does not include it. The stated reason is also not true.
`ocelli_codec::{Registry, register_*_decoders, RawDecoder}` are public and
reachable in the volume build through that edge. Only the ten-line
`build_registry` and the fragment-to-frame extraction (`EncodedFrames`) live
in `remote.rs`, which is gated on `decode-worker`. The refusal is by name and
never a wrong voxel, and every volume-eligible corpus series is native today
(`ct_cmb_mml` is 1.2.840.10008.1.2.1 and `mr_eay131` is 1.2.840.10008.1.2).
So the risk is a usable compressed CT folder refused, not a corrupted one.
Fix: move `build_registry`, `native_decoder`, `byte_order_for` and the
encapsulated frame extraction into a module compiled under
`any(feature = "decode-worker", feature = "volume-worker")`. Decode each
slice through `Registry::decode` with a `FrameDesc`. Refuse by name any
syntax whose `decode_photometric_interpretation` is not `Preserved` for a
monochrome volume. Add a synthetic RLE fixture (PS3.5 G) with hand-computed
voxels. Alternatively, the coordinator records a named deferral in the plan
with its slice, and this becomes a closed limit.

**D3. `crates/ocelli-wasm/src/volume.rs:807-834`. `voxel_bytes`' I16 and U16 arms have no fixture, against the hard rule for pixel arithmetic.**
Every construct that succeeds uses 8-bit unsigned samples. Mutation M6
(`sample.0.max(0.0) as i16`, every negative HU clamped to 0) and mutation M7
(U16 shifted by -32768) both leave all 17 volume tests green. Signed CT
(Pixel Representation 1) is the common clinical case, and a regression there
is the quietly wrong voxel. Fix: add two construct fixtures citing PS3.3
C.7.6.3, a 16-bit signed one with Bits Stored 16 and a 16-bit signed one with
Bits Stored 12 and High Bit 11 with garbage above bit 11. Assert the slice-0
bytes against hand-computed values. The values in "Signed samples" above are
the ones I computed by hand and measured. Add a 16-bit unsigned one with a
sample above 32767.

### Smell

**S1. `crates/ocelli-wasm/src/volume.rs:1092-1093` (fixture default `slope: "1"`, intercept `"0"`). "The volume holds stored values" is not pinned.**
Mutation M4 applies `slope * s + intercept` in the worker before
`voxel_bytes`. It survives all 17 tests, because every construct that
succeeds uses the identity transform. Once C2b's `LutChain` applies the
series transform, that worker-side application is the double application AC7
names ("reads byte 0"). Fix: one construct fixture at slope 2 and intercept
-1024, AC7's pair, asserting that slice 0 holds the stored bytes and not the
modality values.

**S2. `crates/ocelli-wasm/src/volume.rs:1016` and `:568-581`. The Multiframe and MissingFrameOfReference refusals have no test.**
The pass 1 lead ruling S4 says enhanced multi-frame is "refused by name in
this story, with a test", and AC16 asks for one worker-path test per refusal.
`refuse_multiframe` (code 4) is never driven. The `drop_frame_of_reference`
spec field is never set true. My temporary probe showed it answers code 24
correctly. NotOneVolume (code 14) is also undriven. Fix: one test each, with
Number of Frames 2, with the Frame of Reference dropped, and with two Frame of
Reference UIDs.

**S3. `crates/ocelli-wasm/src/volume.rs:60-72` and `:413`. There is no eviction, no budget across residencies, and no named deferral for either.**
The plan (`:640-642`, row 1065) says resident volumes evict
least-recently-used, with an evicted event on the ring. `group_planes`
checks one series against `VOLUME_RESIDENCY_BYTES`, and `residencies` grows
without bound across series. The constant's doc says 256 MiB "holds the
staged copy beside the assembled volume", but nothing counts the staged bytes
(see part (b) D1). Two 200 MB series are both resident, unrefused, and grow
the worker's linear memory toward an allocation trap. The module doc's list
of C2b items does not name eviction. Fix: either implement LRU eviction over
the summed residency bytes with the evicted ring event, or name it in the
module doc and the plan as a C2b item, so it is tracked and not lost.

**S4. `crates/ocelli-wasm/src/volume.rs:764-790` and `:405`. A second native-container reader beside the codec's.**
`remote.rs` reads native Pixel Data through `ocelli_codec::RawDecoder`,
chosen per dispatch path, with the syntax's own word order
(`remote.rs:1721-1738`, `:1609-1619`). The volume path re-serializes OW
words little-endian and always unpacks `ByteOrder::LittleEndian`. That is
equivalent for 16-bit samples. It differs from the codec's handling of 8-bit
cells in OW under Explicit VR Big Endian, where `remote.rs` hands the pair
ordering to the frame index. That shape is rare, but it is the
second-copy-of-pixel-reading pattern HLD section 18 forbids. Fix: decode
native slices through `RawDecoder` over the same shared module D2 adds, so
native and encapsulated take one path.

### Nitpick

**N1. `crates/ocelli-wasm/src/volume.rs:460`. A released event lands on every hold release, including one that leaves the residency resident.**
The plan says the worker pushes "released on a residency release". The test
covers only the last hold. A page reading kind 7 as "the volume is gone"
would be wrong for preset cells 2 and 3. Fix: emit only when the residency
drops, or state in the doc and the plan that kind 7 is a per-viewport hold
release, and test the non-last case either way.

**N2. `crates/ocelli-wasm/src/volume.rs:709` and `crates/ocelli-volume/src/frames.rs:6`.** "PixelSpacing as row millimetres then column millimetres" can be read as "the size along a row first", which is the swap. Table C.7-10's wording is "adjacent row spacing (delimiter) adjacent column spacing". Fix: use the standard's wording, as the AC3 test comment already does ("between rows 0.8").

**N3. `crates/ocelli-wasm/src/volume.rs:145`.** The `_ => 26` arm means a new `VolumeError` variant gets code 26 silently, and the compiler does not ask for a code. Fix: list the level, brick and slab variants by name.

## Verified clean

- **Ring payload.** It matches the plan's 32-byte layout
  (`F-203-design.md:934-937`, `:957-959`). The residency id is a `u64` LE at
  0..8, and the refused kind 3 has the code as a `u32` LE at 8..12 with the
  rest zero. Released kind 7 has the id at 0..8 and zeros after. M8 (code at
  12..16) turns 10 tests red, and M9 (id 0 on release) turns the payload test
  red.
- **Refcount.** M5a (free on first release), M5b (never free) and M10 (no
  dedup of a viewport's hold) each turn
  `a_residency_reference_counts_viewports_and_frees_on_the_last_release` red.
- **Header-only size check before decode.** It runs in `group_planes`
  before `assemble_planes` and before pass 2's first parse of Pixel Data,
  proved by the 2-byte Pixel Data fixture.
- **No pixel export.** The rebuilt `pkg-volume` d.ts carries the seven volume
  exports (`volume_alloc`, `volume_bulk_ticket`, `volume_release_bulk`,
  `volume_stage`, `volume_construct`, `volume_release`,
  `volume_drain_events`). None returns pixel bytes. `volume_drain_events`
  returns the ring copy. `previewCpuCanvasResize` occurs 0 times in the d.ts
  and the js.
- **Bulk channel.** Ticket 0 is never current. A foreign ticket, a wrong
  length, kind 2 and kind 1 without a boundary all refuse and leave the slot.
  A second alloc while one is outstanding refuses.
- **Runbook.** `runbook_body(render_table())` is byte-identical to
  `docs/runbooks/guard-verification.md`. The large diff there is row
  renumbering.
- **Commands.** All were run with
  `CARGO_TARGET_DIR=ocelli-wt/target-f203c`.
  - `cargo test -p ocelli-wasm --no-default-features --features volume-worker`:
    82 lib tests pass, 17 of them volume.
  - `cargo clippy -p ocelli-wasm --no-default-features --features volume-worker --all-targets -- -D warnings`:
    exit 0, with only the vendored `ritk-codecs` warnings.
  - `cargo test -p ocelli-wasm`: 69 pass.
  - `bin/ocelli.sh wasm-volume`: exit 0, 2,976,358 bytes.
  - `rustfmt --check --edition 2024` on `volume.rs` and `lib.rs`: clean.
  - `python3 -m unittest scripts/tests/test_pin_and_size_check.py`: 78 pass.
  - `guard_probe.py --only` on `pins.volume-bindings-absent`,
    `-budget-unmeasured`, `-size-ceiling`, `-module-absent`, `-ceiling-copy`
    and `-render-only-export`: each red for its declared reason with its
    control green.
  - `guard_census.py`: exit 0, 1773 refusals, all claimed, 0 watched by
    nothing.
  - `bin/ocelli.sh gate guards`: ALL GREEN, with 636 refusal probes and 171
    controls.
  - `bin/ocelli.sh gate docs`: ALL GREEN.
  - `prose_check.py`: clean over 2058 files.

F-203 slice C1, pass 3: 2 defects, 0 smells, 0 nitpicks.

Verdict, slice C1: not clean. S1, N2 and N3 are closed with measured
evidence. N1's ruling is met on the absent-record return only. The
unmeasured return carries a dead `+ bindings` statement, the tolerance
returns were not touched, and both accept paths still write a record for a
leaking pack.

F-203 slice C2a, pass 1: 3 defects, 4 smells, 3 nitpicks.

Verdict, slice C2a: not clean. Placement order, the PixelSpacing order, the
Bits Allocated size factor, the refcount and the payload layout are correct
and each is pinned by a test that goes red under mutation. The staged-set
lifecycle contradicts the plan and blocks every re-stage. The encapsulated
refusal is a scope cut the plan does not allow, and its stated reason is
wrong. The signed and unsigned 16-bit conversions and the stored-values
contract have no fixture, so the mutations that break them survive.
