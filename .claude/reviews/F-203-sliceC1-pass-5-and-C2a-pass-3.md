# F-203 slice C1 pass 5 and slice C2a pass 3

Reviewed fix round 3 (6f3597bd) in `ocelli-wt/f203c` against
`.claude/reviews/F-203-sliceC1-pass-4-and-C2a-pass-2.md` and the section
"Lead rulings after slice C2a review pass 2" of `.claude/plans/F-203-design.md`
(c0285a48). I also read slices C1 and C2a whole, `git diff 72c290f5..HEAD --
crates scripts ci docs`. This is a review only and nothing was fixed. Every
mutation and every temporary probe test was applied in place, run, and restored
with `git checkout`. The C1 sandbox probes subclass the `WasmPaths` fixture in
my scratchpad subdirectory `rev-203c1p5` and never touch the real tree. No
`--accept` flag ran against the real tree. `git status` matches what I found
apart from this file.

## Part (a), slice C1 pass 5

### Pass 4 findings

**N1, closed.** `check_volume_size` now computes `bindings` before the
no-.wasm return and appends it there (`scripts/pin_and_size_check.py:697-700`).
`check_video_size` does the same at `:990-994`. Measured in the sandbox:
- Volume with no `.wasm` and the leak in the d.ts, `--with-size`: exit 1. The
  output has "no .wasm found under crates/ocelli-wasm/pkg-volume" and the
  `previewCpuCanvasResize in ocelli_wasm.d.ts` sentence.
- The same with the leak in the js: exit 1, and the js sentence is present.
- Video with no `.wasm` and no d.ts: exit 1, and the output has "The video pack
  did not emit bindings".
- I called `check_volume_size()` and `check_video_size()` directly, so the path
  scan's presence rule could not supply the sentence. Each returns exactly two
  problems, the build sentence and the bindings sentence.
- The five records were unchanged in every case.

Moving each `+ bindings` back off the no-.wasm return turns
`pins.volume-module-absent-bindings` and `pins.video-module-absent-bindings`
red for the wrong reason.

**N2, closed.** `main` now removes duplicate problems with `dict.fromkeys`
before printing (`:1451`). In the sandbox, `--accept-volume --with-size` with
the d.ts leak exits 1 and prints the leak sentence once. The record is
unchanged and "re-baselined" does not appear.

**Pass 4's out-of-slice mpeg2 accept, now fixed in this slice.**
`--accept-mpeg2` runs `check_video_exports(MPEG2_PKG, "mpeg2", MPEG2_EXPORTS)`,
and the write is gated on `not export_problems` (`:1428-1436`). Sandbox results:
- No d.ts, record present: exit 1, "The mpeg2 pack did not emit bindings", the
  record unchanged, no "re-baselined".
- No d.ts, no record: exit 1, and no record was created.
- A d.ts that drops `video_open`: exit 1, "mpeg2 bindings do not export
  video_open", and the record unchanged. To get this I wrapped
  `check_video_exports` so the mpeg2 call uses the real `VIDEO_EXPORTS`, because
  the fixture helper empties `MPEG2_EXPORTS`.
- A path leak in the mpeg2 `.wasm`: exit 1, and the record unchanged.
- Control: a healthy pack exits 0 and re-baselines.

Removing the `not export_problems` gate turns
`test_mpeg2_accept_refuses_missing_bindings_without_writing_its_record` red.
See N1 for what the probe does not catch.

**The three new probes**, each run with `python3 scripts/guard_probe.py --only`:
- `pins.volume-module-absent-bindings`: red for its declared reason, control
  green.
- `pins.video-module-absent-bindings`: red for its declared reason, control
  green.
- `pins.mpeg2-accept-bindings`: red for its declared reason, control green.

### Defect

None.

### Smell

None.

### Nitpick

**N1. `scripts/guards/catalogue.py:11400-11408`. `pins.mpeg2-accept-bindings` cannot see the write it was added to prevent.**
- **Failure scenario.** I reverted only the write gate at
  `scripts/pin_and_size_check.py:1435`, back to
  `if args.accept_mpeg2 and not path_problems:`. With that change the probe
  still reported "red for its declared reason". The export check still appends
  its sentence and the run still exits 1, while the record is rewritten. The
  probe only matches the message and the exit code. Only the unit test
  `test_mpeg2_accept_refuses_missing_bindings_without_writing_its_record` sees
  the write. The video and volume accept probes have the same shape.
- **Fix.** Either have the probe check that the record is unchanged, for
  example by asserting "re-baselined" is absent from the output, or say in the
  probe's note that the unit test is what pins the write.

### Outside this slice, not counted

`check_mpeg2_size` (`:1170-1208`) is F-242's check. Its no-.wasm return, its
absent-record return, its unmeasured return and its tolerance return still
return before `check_video_exports(MPEG2_PKG, ...)`. That is the pass 3 D1
shape on F-242's module. The accept path now refuses, so the gap is a leak that
goes unnamed rather than unrefused. It is raised here for the coordinator.

## Part (b), slice C2a pass 3

### Pass 2 findings

**D1. The ruled rule is implemented for a single candidate, but not when
eviction frees too little. Open in part, see D1 below.**
`evict_for` now filters candidates with
`residency.holds.iter().all(|held| *held == viewport)`
(`crates/ocelli-wasm/src/volume.rs:625-652`). The filter keeps residencies no
viewport holds and residencies only the constructing viewport holds. When no
candidate remains, `evict_for` returns `ResidencyExceeded`, which reaches the
refused event through `construct_or_refuse`. I re-ran the review's scenarios
in a temporary test, since removed:
- **Three cells, budget 20, two 12-byte series.** Viewports 1, 2 and 3 hold
  series 50, then viewport 1 constructs series 60. The construct returns 0.
  Exactly one event lands, kind 3 (refused), for viewport 1, with code 22
  (`ResidencyExceeded`). Series 50 keeps its id and its holds `[1, 2, 3]`. No
  evicted event lands.
- **The pass 2 loop.** I alternated cells 2 and 1 for three rounds, each round
  constructing series 60 and then series 50. Three events landed and none was
  an evicted event. Series 50 kept its id, so the livelock is gone.
- **Sole holder.** Viewports 2 and 3 release series 50, then viewport 1
  constructs series 60. The construct succeeds, series 50 is gone, and one
  evicted event carries series 50's id.
- **Unheld residency first.** The committed test
  `a_residency_held_by_nobody_is_evicted_first` (`:2712`) plants an unheld
  residency through the test seam. The construct evicts that residency and
  keeps the viewport's own older one.

The three committed tests at `:2581`, `:2644` and `:2712` pin these arms. The
mutations, each restored:

| Mutation | Red in the committed suite |
|---|---|
| MA, hold check removed (`.filter` always true), evicts held volumes again | 2: `a_volume_other_cells_hold_survives_a_refused_over_budget_construct`, `a_volume_only_the_constructing_viewport_holds_is_evicted_for_its_own_construct` |
| MB, most recent first (`max_by_key`) | 3: `a_residency_held_by_nobody_is_evicted_first`, `an_adopt_refreshes_the_recency_the_eviction_reads`, `a_third_series_exceeding_the_summed_budget_evicts_the_least_recently_used` |

The ruling's "evicts nothing" clause is not met when the evictable residencies
free some room but not enough. That case is the new D1.

**S1, closed in part.** The ruling commit amended plan lines 625-626, 888-889,
the ownership-table assembly row and AC16. Lines 611, 1034 and 1445 still
contradict the rulings. That is the new S1.

**N1, closed.** `a_sixteen_bit_rle_series_decodes_its_two_byte_planes_most_significant_first`
(`:2368`) stages two 16-bit slices, each one RLE fragment with two segments.
I recomputed it by hand from PS3.5 Annex G:
- **Header, G.5.** Sixteen LE `u32`s. The count is 2. Segment 1 starts at 64.
  Segment 2 starts at 64 plus the first segment's length, which is 70 for
  slice 0 and 72 for slice 1, both even. The thirteen unused offsets are 0
  (`rle_two_segment_fragment`, `:1458`).
- **Byte planes, G.2.** At Bits Allocated 16 there is one sample with two byte
  planes. The most significant plane is in segment 1 and the least significant
  in segment 2.
- **PackBits, G.3.1.** A control n of 0 to 127 copies n+1 literals. A control
  of 129 to 255 repeats the next byte 257-n times. Each row is encoded on its
  own, 2 rows of 3.
- **Slice 0.** The high plane `[2,1,3,5, 254,9]` decodes to 1,3,5 | 9,9,9. The
  low plane `[2,2,4,6, 254,10]` decodes to 2,4,6 | 10,10,10. The voxels are 258,
  772, 1286, 2314, 2314, 2314. As LE `u16` bytes that is
  `[2,1, 4,3, 6,5, 10,9, 10,9, 10,9]`, which matches the assertion.
- **Slice 1.** The high plane `[2,16,32,127, 2,128,0,255]` decodes to 16,32,127
  | 128,0,255. The low plane `[2,0,0,255, 2,0,1,255]` decodes to 0,0,255 |
  0,1,255. The voxels are 4096, 8192, 32767, 32768, 1, 65535, unsigned. As LE
  bytes that is `[0,16, 0,32, 255,127, 0,128, 1,0, 255,255]`, which matches.

M1 sets `byte_in_sample = plane % bytes_per_sample` in
`crates/ocelli-codec/src/rle.rs:51`, which is LSB-first. It turns this test red
with left `[1,2,3,4,5,6,9,10,9,10,9,10]`, and no other committed test. I
restored it with `git checkout`.

**N2, closed.** The comment now reads "64, 28". 40000 - 32768 = 7232 = 0x1C40,
which is LE bytes 64, 28.

**N3, closed in the code and open in the plan.** The `VOLUME_RESIDENCY_BYTES`
doc now says the budget bounds the resident set and that the peak is about
twice the budget (`:77-81`). Plan line 611 still claims the peak. See S1.

### Defect

**D1. `crates/ocelli-wasm/src/volume.rs:625-652`. A refused construct can still evict. `evict_for` removes candidates one at a time before it knows they free enough, so a construct that is then refused `ResidencyExceeded` has already evicted the constructing viewport's own volume and pushed its evicted event.**

The ruling says that when the evictable residencies free too little, "the
construct refuses `ResidencyExceeded` by name, lands the refused event, keeps
the cell's last plane, and evicts nothing". Four comments repeat that
guarantee: the module doc (`:39`), the construct comment (`:506`), the
`evict_for` doc (`:624`) and the `volume_construct` export doc (`:1124`). The
loop does not keep it. It evicts the least recently used candidate and
re-checks. If no candidate remains, it returns `Err` with the earlier evictions
already applied.

I measured this with a temporary test, since removed:
- Budget 30. Viewport 1 holds series 80 (8 bytes). Viewport 2 holds series 81
  (16 bytes).
- Viewport 1 constructs series 82 (16 bytes). That is 24 + 16 = 40, over 30.
- Series 80 is the only candidate. Evicting it leaves 16 + 16 = 32, still over
  30.
- The construct returns 0. The events are `[1, 3]`, an evicted event and then a
  refused event. `residency_holds(80)` is `(0, [])`.

So the cell is told it was refused and keeps its last plane, but its volume is
gone. The evicted event then sends it through the pressure row's re-stage and
re-construct of a series it has just been told it keeps. On the remote route
that is a refetch (`F-203-design.md:1047`).

At production scale the case is ordinary:
- Cell 1 holds a small prior series. Cell 2 holds a 157 MB CT.
- Cell 1 replaces its series with another 157 MB CT. That totals 374 MB against
  256 MiB.
- Cell 1's own volume is evicted, and the construct is still refused.

No voxel is wrong, but the refusal contract AC16 depends on ("resident state is
untouched", "keeps the last plane") does not hold. The `bytes` in the returned
`ResidencyExceeded` is also computed after the partial eviction, so it
understates the total the construct asked for.

**Fix.** Choose the victims before removing anything:
1. Walk the filtered candidates least recently used first, adding up their
   bytes until `resident - freed + needed <= budget`.
2. If the candidates run out first, return `ResidencyExceeded` with
   `bytes = resident + needed` and leave the table untouched.
3. Otherwise remove exactly the chosen set and push one evicted event each.

Pin it with the three-residency case above. Assert the answer is 0, the events
are exactly one refused event and no evicted event, and series 80 keeps its id
and holds.

### Smell

**S1. `.claude/plans/F-203-design.md:611`, `:1034` and `:1445`. The plan still states the two rules the coordinator retired.**
- `:611` says "the peak linear memory is the staged bytes plus the volume,
  pinned by the budget test". The third ruling says no sentence claims that.
- `:1034`, a state-table row, still reads "A construct request names one
  instance index twice | Refused by name before any parse, so the staged set
  is duplicate-free by construction".
- `:1445`, the worker-path test list, still names "the repeated-instance-index
  refusal and `DuplicatePosition`" and "the residency budget pin test over the
  peak".

The ruling commit amended the four places pass 2 cited, but not these.

**Failure scenario.** At sprint close, `:1445`'s evidence list cannot be met
because no repeated-index refusal exists. A later reader following `:1034`
could also restore the refusal and code 1, which brings back the series that
can never be re-staged.

**Fix.** Amend all three to say:
- a re-stage replaces the slot.
- code 1 is retired.
- the budget bounds the resident set and the peak is about twice it.

This is the coordinator's file, so it is raised for the coordinator.

### Nitpick

None.

### Final read of C1 and C2a whole

I read `git diff 72c290f5..HEAD -- crates scripts ci docs`. In fix round 3,
`volume.rs`, `pin_and_size_check.py`, `catalogue.py`, the unit tests and the
regenerated runbook are new. Everything else is unchanged since pass 4 / pass 2
and was re-read for regressions. Nothing new beyond D1 and S1:

- **Voxel placement.** Slices are placed in the public `order` with the sorted
  index (`:480-495`). Each slice is decoded per arrival through the record of
  the same arrival.
- **Conversion.** `voxel_bytes` maps U8, I16 and U16 from masked,
  sign-extended `Stored` values. `describe` in
  `crates/ocelli-volume/src/lib.rs:1271-1289` refuses signed 8-bit and every
  other allocation by name, so the `as u8` cast never meets a negative value.
  The 16-bit RLE fixture adds the codec's LE container to the evidence for the
  `ByteOrder::LittleEndian` unpack.
- **Residency accounting.** `bytes` is `volume.data.len()`. The per-series
  header check and `evict_for` read the same `residency_budget`. The adopt path
  stamps recency and adds no bytes. `release` drops a residency only on its
  last hold. The defect is the partial eviction in D1.
- **Unchanged since pass 4 / pass 2.** `decode_support.rs`, `remote.rs`,
  `frames.rs`, `lib.rs` and `Cargo.toml` match what pass 4 / pass 2 verified.

### Observations, not counted

- The `a_residency_held_by_nobody_is_evicted_first` test plants a state that no
  public surface can produce, which its comment says, because `release` drops a
  residency on its last hold. The ruling's "no viewport holds" arm is live only
  if C2b or a later slice leaves unheld residencies in the table.
- While writing the probe tests, I found that a 3 by 3 8-bit OB fixture (odd
  Value Length) and a 1-row fixture both refuse in the test file builder. Those
  are the fixture's limits, not the product's, and I resized the probes.
- `bin/ocelli.sh wasm-volume` builds 4,254,779 bytes, against 4,254,509 at pass
  4. `ci/wasm-volume-size.json` is still absent by design.

## Verified clean

- **Commands.** All were run with
  `CARGO_TARGET_DIR=/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/target-f203c`.

  | Command | Result |
  |---|---|
  | `cargo test -p ocelli-wasm --no-default-features --features volume-worker` | 98 lib plus 5 pass |
  | `cargo test -p ocelli-wasm --no-default-features --features decode-worker` | 20, 11, 2 and 8 pass |
  | `cargo clippy ... --features volume-worker --all-targets -- -D warnings` | exit 0, only the vendored `ritk-codecs` warnings |
  | `cargo clippy ... --features decode-worker --all-targets -- -D warnings` | exit 0, only the vendored `ritk-codecs` warnings |
  | `cargo test -p ocelli-wasm` | 69 plus 5 pass |
  | `cargo check -p ocelli-wasm --no-default-features --features volume-worker --target wasm32-unknown-unknown` | exit 0, the known `Residency.volume` dead-code warning (C2b reads it) |
  | `bin/ocelli.sh wasm-volume` | exit 0. `previewCpuCanvasResize` appears 0 times in the d.ts and in the js |
  | `rustfmt --check --edition 2024` on `volume.rs`, `decode_support.rs`, `remote.rs`, `lib.rs` and `frames.rs` | clean |
  | `python3 -m unittest scripts/tests/test_pin_and_size_check.py` | 85 pass |
  | `python3 scripts/guard_census.py` | exit 0, 1776 refusals, all claimed, 0 watched by nothing |
  | `bin/ocelli.sh gate guards` | ALL GREEN |
  | `bin/ocelli.sh gate docs` | ALL GREEN |
  | `python3 scripts/prose_check.py` | clean over 2060 files |

- **Mutations.** MA, MB and M1 above, plus three C1 reverts: the volume no-.wasm
  join, the video no-.wasm join and the mpeg2 write gate. Each went red where
  stated, and all were restored with `git checkout`.

F-203 slice C1, pass 5: 0 defects, 0 smells, 1 nitpick.

Verdict, slice C1: clean. Both pass 4 nitpicks are closed, measured in a
sandbox. The mpeg2 accept now refuses bindingless packs and packs missing an
export without writing. The nitpick is a probe that matches the message but not
the absent write.

F-203 slice C2a, pass 3: 1 defect, 1 smell, 0 nitpicks.

Verdict, slice C2a: not clean.
- **Holds the ruling.** Eviction no longer takes another cell's volume. The
  three-cell refusal, the sole-holder eviction and the unheld-first order are
  all measured. The two-series loop is gone. The 16-bit RLE fixture
  recomputes by hand from PS3.5 Annex G and goes red when the segment order is
  swapped.
- **Breaks the ruling.** A construct can evict its own viewport's volume and
  then still be refused. That breaks the ruling's "evicts nothing" and the
  "resident state untouched" guarantee that four comments and AC16 depend on.
- **Plan text.** Three plan sentences still state the retired repeated-index
  refusal and the peak claim.
