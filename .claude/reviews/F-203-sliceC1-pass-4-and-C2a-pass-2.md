# F-203 slice C1 pass 4 and slice C2a pass 2

Reviewed `git diff 1d158315..HEAD` in `ocelli-wt/f203c`. That covers fix round 1
(f4fa0e00) and fix round 2 (a4ac1b37), which answer
`.claude/reviews/F-203-sliceC1-pass-3-and-C2a-pass-1.md`. This is a review
only and nothing was fixed. I applied each mutation and each temporary probe
in place, ran it, and restored it with `git checkout`. `git status` matches
what I found apart from this file. Scratch work lived in my own scratchpad
subdirectory `rev-203c1p4`. I ran no `--accept` flag against the real tree.

## Part (a), slice C1 pass 4

### Pass 3 findings

**D1, closed.** Each record early return in `check_volume_size` (absent,
unmeasured or missing `bytes`, tolerance) and in `check_video_size` (absent,
tolerance) is now one `[...] + bindings` expression. The glued comment at the
old `:701` is back on its own line. I measured this in a sandbox subclass of
the `WasmPaths` fixture, never against the real tree. I planted the
render-only `previewCpuCanvasResize` in the pkg-volume d.ts, or in the js for
the missing-bytes case, or deleted the pkg-video d.ts:
- volume record absent: exit 1, "is absent" plus the binding sentence.
- volume `{"unmeasured": true, ...}`: exit 1, both sentences.
- volume `{"tolerance": 0.05}` with no `bytes`, leak in the js: exit 1,
  "is unmeasured" plus the binding sentence for `ocelli_wasm.js`.
- volume tolerance 0.10: exit 1, both sentences.
- volume over the ceiling: exit 1, both sentences.
- video record absent, d.ts deleted: exit 1, both sentences.
- video tolerance 0.10, d.ts deleted: exit 1, both sentences.

In every case the five records (render, decode, video, mpeg2, volume) were
byte-identical afterwards, or still absent. The three new unit tests cover the
unmeasured and the two tolerance returns.

**D2, closed.** `main` now runs `check_video_exports(VIDEO_PKG)` and
`check_volume_exports(VOLUME_PKG)` before the accept writes
(`scripts/pin_and_size_check.py:1416-1429`). Measured in the same sandbox:
- `--accept-volume` with the leak in the d.ts and no record: exit 1, the
  binding sentence, no "re-baselined", and no record was created.
- `--accept-volume` with the leak in the js: exit 1, and the record was
  unchanged.
- `--accept-volume` with the d.ts deleted: exit 1, "did not emit bindings",
  and the record was unchanged.
- `--accept-volume --with-size` with the leak: exit 1, and the record was
  unchanged.
- `--accept-video` with the d.ts deleted, with and without a record: exit 1,
  and the record was unchanged or still absent.
- Control: `--accept-volume` on the healthy fixture exits 0 and
  re-baselines.

The two new accept tests assert exit 1 and unchanged record bytes.
`guard_probe.py` gains `--accept-video` in the shared control, and the probe
budget moves from 114 to 117.

### Defect

None.

### Smell

None.

### Nitpick

**N1. `scripts/pin_and_size_check.py:689` (volume) and `:983` (video). The no-.wasm return still runs before the bindings check.**
The ruling says the bindings check runs before every early return, and this
return is the one it does not cover. A pack with no `.wasm` and a leaking d.ts
gets only "no .wasm found". The answer is still red, because the path scan's
presence rule also refuses it, and the accept path's export check runs
regardless. So the leak is unnamed rather than unrefused. Fix: compute
`bindings` first and append it here too, or state the exception in the comment
at `:691`.

**N2. `scripts/pin_and_size_check.py:1416-1429`. `--accept-volume --with-size` names the same leak twice.**
The accept export check and `check_volume_size` both append the same sentence.
This is cosmetic. Fix: skip the size-side bindings when `export_problems`
already carries them, or de-duplicate `problems` before printing.

### Outside this slice, not counted

`--accept-mpeg2` (`:1426`) still writes its record without
`check_video_exports(MPEG2_PKG, "mpeg2", MPEG2_EXPORTS)`. In the sandbox, with
the pkg-mpeg2 d.ts deleted, it exits 0 and prints "mpeg2 wasm re-baselined".
This is the pass 3 D2 shape on F-242's module. It is not F-203's diff, so it is
raised here for the coordinator to file and is not counted.

## Part (b), slice C2a pass 2

### Pass 1 findings

**D1, closed.** `stage` now replaces a slot whose index is already staged
(`volume.rs:384-397`). A successful construct removes the series' staged set,
on the build path at `:505` and on the adopt path at `:426`. A refusal keeps
the set. Mutation M5 (push instead of replace) turns
`restaging_an_index_replaces_its_slot` red. M6 (no drop after construct) turns
`staged_slots_drop_after_each_successful_construct` red. `RepeatedIndex` is
retired, and code 1 is left unused on purpose. See S1 for the plan text this
leaves behind.

**D2, closed.** Encapsulated Pixel Data now decodes through `Registry::decode`
(`volume.rs:982-998`), using the registry from `decode_support::build_registry`,
which is built once per construct. A syntax the registry does not make
`Available` is refused as `UnsupportedSyntax` (code 6) in the header pass
before any decode. The MPEG-2 test pins that refusal, and the refusal keeps
the staged set.

**D3, closed.** The test module gained three 16-bit fixtures: signed 16/16,
signed 12/11 with garbage above bit 11, and unsigned above 32767. I
re-derived each value by hand from PS3.3 C.7.6.3.1:
- 0xFC18 is -1000.
- 0x0FFF masks to 12 bits and sign-extends to -1, which is bytes 255,255.
- 0x0800 is -2048, which is 0xF800, bytes 0,248.
- 0xF7FF masks to 0x7FF = 2047.
- 0x1000 masks to 0.
- 0x9C40 is 40000.

All match the asserted bytes. M7 (no sign extension in
`StoredBits::stored_sample`) turns both signed fixtures red.

**S1, closed.** `the_volume_holds_stored_values_and_not_the_rescaled_ones`
stages slope 2 and intercept -1024 and asserts the stored bytes. M8 (apply
`slope * s + intercept` in the worker before `voxel_bytes`) turns it red.

**S2, closed.** These now have tests: Multiframe (code 4),
MissingFrameOfReference (code 24) and NotOneVolume with two FoR UIDs
(code 14).

**S3, closed as implemented, but see D1 below.** Eviction now runs. It is
least-recently-used under a summed budget, and it lands an evicted event on
the ring.

**S4, closed.** Native slices go through
`decode_support::cache_native_words` and the registry's `RawDecoder`, chosen
per dispatch path (`volume.rs:1000-1016`). This is the same code the remote
route calls. The worker no longer has a native reader of its own.

**N1, closed.** Kind 7 is documented as a per-viewport hold release
(`volume.rs:530-540`). The refcount test now asserts the released event and
its residency id on the non-last release.

**N2, closed.** The PixelSpacing comments in `frames.rs:6-8` and
`volume.rs:871-875` now use Table C.7-10's row-then-column wording.

**N3, closed.** The level, brick, slab and plane variants are named on code 26
(`volume.rs:145-158`), so a new `VolumeError` variant fails to compile until
someone gives it a code.

**The round 1 `git checkout -- volume.rs`.** I compared the test function sets
across 1d158315, f4fa0e00 and HEAD:
- 1d158315 to f4fa0e00 removes only
  `construct_refuses_a_repeated_instance_index_before_any_parse`, which
  retired with replace semantics.
- f4fa0e00 to HEAD removes only `an_encapsulated_pixel_data_refuses_by_name`,
  which became `a_syntax_the_registry_does_not_register_refuses_by_name`.

Every other pass 1 test is present. Every pass 1 finding's fix is present at
HEAD, as listed above. The non-test surface of 1d158315 also survives: the
bulk channel, the ring payload, the refcount, `group_planes` before decode,
and the export set in the rebuilt d.ts. Nothing from before the checkout was
lost.

### Decode fixtures, hand-recomputed

**RLE Lossless (PS3.5 Annex G).**
- Header (G.5): sixteen LE `u32`s. The segment count is 1, segment 1 starts
  at offset 64 (the header's end), and the fourteen unused offsets are 0.
- Byte planes (G.2): 8-bit, one sample, so there is one segment, the
  most-significant (and only) byte plane.
- PackBits (G.3.1): a control n of 0..127 copies n+1 literals. A control of
  129..255 (-1..-127) repeats the next byte 257-n times. 128 is a no-op.
- Slice 0, `[255,10, 0,11, 2,13,14,15]`: 10,10 | 11 | 13,14,15, giving
  10,10,11,13,14,15.
- Slice 1, `[2,20,21,22, 255,23, 0,24]`: 20,21,22 | 23,23 | 24.

Each row is encoded separately and no run crosses a row (G.3.1). Both segments
are 8 bytes, which is even, and the fragment is 72 bytes. The asserted voxels
match.

**Explicit VR Big Endian, 8-bit OW (PS3.5 7.3 and 8.1.1).**
- An 8-bit cell in OW packs two cells per word, the first cell in the low
  byte.
- Under Big Endian the word is serialized high byte first.
- Canonical 10,11,12 plus one pad cell 0 gives word 0x0B0A, serialized 11,10,
  and word 0x000C, serialized 0,12.
- So the physical Value is `[11,10,0,12]` and decodes to 10,11,12. Slice 1
  works the same way: `[21,20,0,22]` decodes to 20,21,22.

The asserted voxels match. M2 (`to_le_bytes` on the BigEndian arm of
`cache_native_words`) turns this test red.

### Remote route unchanged by the move

`git diff 1d158315..HEAD -- crates/ocelli-wasm/src/remote.rs` is a move:
- `EncodedFrames`, `cache_encoded_frames`, `encapsulated_total`,
  `build_registry`, `native_decoder`, `byte_order_for`, `cache_native_words`,
  `photometric_name` and `PIXEL_DATA` are deleted.
- The bodies in `decode_support.rs` are identical apart from the error type.
- `map_codec_support` maps `Decode` to `Decode`, `Attribute` to `Attribute`
  and `TooLarge` to `TooLarge`. The removed `map_frame_index` mapped every
  `FrameIndexError` to `Decode`, and `SharedCodecError::Decode` does the same,
  so every refusal keeps its variant.

No test in `remote.rs` changed. `cargo test -p ocelli-wasm --no-default-features
--features decode-worker` passes, and so does `cargo test -p ocelli-wasm`.

### Eviction against plan 632-660 and row 1065

- **LRU.** It evicts the residency with the smallest `last_used`
  (`volume.rs:621-627`). A construct stamps the residency on the build path
  and on the adopt path. M3 (`max_by_key`) turns all three eviction tests red.
- **Summed budget.** The loop sums `residency.bytes` and adds `needed`. M4
  (compare `needed` alone) turns all three red. The per-series
  `ResidencyExceeded` check reads the same field.
- **Evicted event.** Kind 1, the residency id as a `u64` LE at bytes 0..8,
  and viewport `u32::MAX`, which is the plan's 32-byte layout
  (`F-203-design.md:932-937`).
- **Held volumes.** These are evicted (`a_held_volume_is_still_evicted_on_pressure`).
  `release` drops a residency on its last hold, so every resident volume is
  held. A hold exemption would make eviction dead code, which makes the "no
  hold exemption" reading the only live one. See D1 for what this costs.
- **Refused construct.** `evict_for` runs only after the last `place`
  (`:500`), and nothing fallible follows it. A refusal at any earlier step
  returns before eviction. The `ResidencyExceeded` arm of the summed test
  asserts both residents and the refused staged set survive.
- **Budget seam.** `set_residency_budget` is `#[cfg(test)]`, and so is the
  `write_bulk` seam. The field is private, written only in `new()` with
  `VOLUME_RESIDENCY_BYTES` and by that setter. `volume` compiles only under
  `all(feature = "volume-worker", any(test, target_arch = "wasm32"))`, and
  `cfg(test)` is never set for a dependent or a wasm-pack build. No shipped
  build can reach the seam.

### Defect

**D1. `crates/ocelli-wasm/src/volume.rs:613-641` and `:2470`. Eviction takes a residency other cells still hold, which is the failure AC17 names, and two series whose sum exceeds the budget evict each other forever.**

The plan contradicts itself here, and the implementation took the eviction
side without a ruling:
- The series-replace state row (`F-203-design.md:1037`) and the preset row
  (`:1041`) say cells 2 and 3 "keep stepping on the old residency", with
  failure "no release pulls the volume from the other cells".
- AC17 (`:1107`) lists "a series replace in one cell that evicts the volume
  the other preset cells draw" as a failure.
- The plan's replace order (`:890-892`) is "stages the new set, constructs and
  releases that cell's hold", so the old residency is still held by all three
  cells when the new series constructs.

When the old volume plus the new one exceed the budget, `evict_for` drops the
old residency, which cells 2 and 3 are drawing. The eviction row (`:1047`)
then has those cells re-stage and re-construct. That construct evicts the
series cell 1 just built, cell 1 re-stages, and so on with no end.

I measured this with a temporary test, since removed:
- Budget 20, two 12-byte series.
- Viewports 1, 2 and 3 hold series 50, then viewport 1 constructs series 60.
- Series 50 is gone (`holds (0, [])`).
- Three rounds of the plan's re-stage and re-construct, alternating cells
  2 and 1, each evict the other's held volume. That is seven evicted events
  and neither volume stays.

At production scale, two 512 by 512 by 300 16-bit CT series are about
157 MB each, and 314 MB is over the 256 MiB budget. So a prior and a current
CT side by side, or a preset series replace on one of them, is enough. On the
local route the result is a livelock of decodes. On the remote route it is
also a refetch loop (`:1047`).

Fix: the coordinator rules which plan sentence wins. One rule that satisfies
both the replace rows and the eviction row: evict least-recently-used only
among residencies whose every hold is the constructing viewport's own, a
volume that viewport is about to stop drawing. Otherwise refuse the new
construct by name, for example `ResidencyExceeded` against the summed budget,
and keep the last plane. That makes eviction a cost the asking cell pays and
never one it imposes on another cell. Pin it with the preset-replace test
above, asserting that cells 2 and 3 keep their residency, and with a
two-series test asserting no ping-pong. Then replace
`a_held_volume_is_still_evicted_on_pressure` under the ruled rule.

### Smell

**S1. `.claude/plans/F-203-design.md:625-626`, `:888-889`, `:1004` and AC16 at `:1106`. The plan still requires a repeated-instance-index refusal with a worker-path test, and the code retired it.**

Pass 1 D1 asked the coordinator to rule how "a later stage of the same index
replaces the slot" (row 1064) coexists with "a repeated instance index in one
construct request refuses by name before any parse". The fix followed row
1064, which is right, but the plan was not amended:
- AC16 still lists "repeated instance index" among the refusals, each needing
  a worker-path test.
- `:888-889` still says the set is "duplicate-free" because a repeated index
  refuses.
- The code comment at `volume.rs:114-120` is the only record of the
  retirement.

At sprint close, AC16's evidence row cannot be satisfied as written. A later
reader may also "restore" the refusal and its code 1, which would bring back
the never-re-stageable series. Fix: amend those four places to say a re-stage
replaces the slot, so the staged set cannot hold a repeat, and that code 1 is
retired. `DuplicatePosition` stays the refusal for two distinct indices
holding one position, which `two_instances_of_one_file_refuse_duplicate_position`
already pins.

### Nitpick

**N1. `crates/ocelli-wasm/src/volume.rs:2276`. The RLE fixture is 8-bit, one segment, so the volume route does not exercise the byte-plane order.**
M1, changing `byte_in_sample` in `ocelli-codec/src/rle.rs` to LSB-first,
leaves all 95 volume tests green. `cargo test -p ocelli-codec --test rle`
catches it with 4 red, so the codec is covered. CT RLE is 16-bit, two
segments, and the worker's `frame_desc` handing Bits Allocated 16 to the
codec is unpinned on this route. Fix: add one 16-bit two-segment slice (MSB
plane first, G.2) with a hand-computed value above 255.

**N2. `crates/ocelli-wasm/src/volume.rs:1964`. The comment's mutated bytes are wrong.**
40000 - 32768 = 7232 = 0x1C40, which is bytes 64, 28 and not 0, 28. Fix: write
"64, 28".

**N3. `crates/ocelli-wasm/src/volume.rs:67-75` and `F-203-design.md:611`. The peak linear memory claim no longer holds.**
Eviction runs after the new volume is decoded, which is what keeps a refused
construct from touching the resident set. So the peak is the resident set,
plus the new volume, plus its staged bytes, up to about twice the budget. The
constant's doc says 256 MiB "holds the staged copy beside the assembled
volume", and the plan says "the peak linear memory is the staged bytes plus
the volume". Fix: state the real bound in the doc and the plan, or rule that
eviction precedes decode.

### Observations, not counted

- `bin/ocelli.sh wasm-volume` now builds a 4,254,509-byte module, up from
  2,976,358 at pass 3. That is the six codec families D2's ruling links.
  `ci/wasm-volume-size.json` is still absent, by design until the
  coordinator's integration accept, and that accept is where this growth
  gets recorded and justified.
- `cargo check --target wasm32-unknown-unknown` warns that
  `Residency.volume` is never read. This is pre-existing at 1d158315, and C2b
  is its reader.

## Verified clean

- **Mutations**, each restored with `git checkout`:

  | Mutation | Result |
  |---|---|
  | M1, RLE segment order | volume suite green, codec `--test rle` 4 red (N1) |
  | M2, Big Endian swap | 1 red |
  | M3, LRU evicts the most recent | 3 red |
  | M4, per-series budget | 3 red |
  | M5, re-stage pushes | 1 red |
  | M6, no staged drop | 1 red |
  | M7, no sign extension | 2 red |
  | M8, modality in the worker | 1 red |

- **No pixel export.** The rebuilt `pkg-volume` d.ts carries the seven volume
  exports. `previewCpuCanvasResize` occurs 0 times in the d.ts and in the js.
- **Commands.** All were run with `CARGO_TARGET_DIR=ocelli-wt/target-f203c`.

  | Command | Result |
  |---|---|
  | `cargo test -p ocelli-wasm --no-default-features --features volume-worker` | 95 lib tests plus 5 pass |
  | `cargo test -p ocelli-wasm --no-default-features --features decode-worker` | 20, 11, 2 and 8 pass |
  | `cargo clippy -p ocelli-wasm --no-default-features --features volume-worker --all-targets -- -D warnings` | exit 0, only the vendored `ritk-codecs` warnings |
  | `cargo clippy -p ocelli-wasm --no-default-features --features decode-worker --all-targets -- -D warnings` | exit 0, only the vendored `ritk-codecs` warnings |
  | `cargo test -p ocelli-wasm` | 69 plus 5 pass |
  | `cargo check -p ocelli-wasm --no-default-features --features volume-worker --target wasm32-unknown-unknown` | exit 0 |
  | `bin/ocelli.sh wasm-volume` | exit 0 |
  | `bin/ocelli.sh wasm-decode` | exit 0 |
  | `rustfmt --check --edition 2024` on `volume.rs`, `decode_support.rs`, `remote.rs`, `lib.rs` and `frames.rs` | clean |
  | `python3 -m unittest scripts/tests/test_pin_and_size_check.py` | 83 pass |
  | `python3 scripts/decode_graph_check.py` | OK |
  | `python3 scripts/guard_census.py` | exit 0, 1776 refusals, all claimed, 0 watched by nothing |
  | `bin/ocelli.sh gate guards` | ALL GREEN |
  | `bin/ocelli.sh gate docs` | ALL GREEN |
  | `python3 scripts/prose_check.py` | clean over 2059 files |

F-203 slice C1, pass 4: 0 defects, 0 smells, 2 nitpicks.

Verdict, slice C1: clean. D1 and D2 are closed, measured against every early
return and both accept flags in a sandbox. The two nitpicks are wording and
duplication.

F-203 slice C2a, pass 2: 1 defect, 1 smell, 3 nitpicks.

Verdict, slice C2a: not clean. Every pass 1 finding is closed with measured
evidence:
- The RLE and Big Endian fixtures recompute by hand from PS3.5.
- The remote move is exact.
- The budget seam is test-only.
- Seven of the eight mutations go red in the volume suite, and the eighth is
  caught by the codec suite.

The eviction policy takes volumes other cells hold, against AC17 and the
replace rows, and it livelocks two series held side by side. That needs a
coordinator ruling before the fix. The plan still requires the retired
repeated-index refusal.
