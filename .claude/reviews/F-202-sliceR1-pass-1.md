# F-202 slice R1, review pass 1

Reviewed commit `1f68e6b9` in the detached checkout `ocelli-wt/f202-rev`.
In scope: the AC16, AC19 and AC21 fixture rows, the padding row, and the
padding fix in `crates/ocelli-wasm/src/remote.rs`. I read the acceptance
extract `.claude/scratch/F-202-sliceR.md` in full. I recomputed every
expected value from PS3.3 and HLD 18.2 before I read the code's answer.

## Defects

None.

## Smells

**S1. A padding refusal fails the whole remote decode, but on the local route it fails only the image's own window.**
`crates/ocelli-wasm/src/remote.rs:1118`.
Take a windowless monochrome instance whose padding attributes cannot be
read. Two examples are a Pixel Padding Range Limit with no Pixel Padding
Value, or a declared range above 24 stored bits.

- **Local route.** `file_window_of` (`examples/folder-viewer/src/preview.rs:1664`
  to `:1670`) keeps the frame and carries `Err` only in `held.auto`. A series
  window or an explicit request window still draws the frame, as
  `preview.rs:2091` to `:2096` and `:2077` show.
- **Remote route.** `staged.padding.map_err(...)?` returns `Err(Attribute)`
  from `decode_staged` itself. No samples are transferred, so no window the
  page sends can draw the frame.

The cross-route claim "exactly as the local route" is therefore true for a
readable range and false for an unreadable one. This is a named refusal, not
a quietly wrong pixel. Before this slice the same file drew with an unpadded
window, so the change is still an improvement.

**Fix.** Pick one:
- Carry the refusal in the record, for example as a refused automatic-window
  source, and transfer the samples. The page can then apply a series or user
  window, as the local route allows.
- Record the narrower remote behaviour as a declared difference in the plan
  row.

Either way, add a fixture for it (see S2).

**S2. Nothing tests the carried padding refusal branches.**
`crates/ocelli-wasm/src/remote.rs:1397` to `:1400` and `:1118`.
I mutated the bound `bits_stored > EXACT_STORED_BITS` to `bits_stored > 64`
and the whole `ocelli-wasm` decode-worker suite stayed green, 20, 14, 2 and 8
passing. No fixture covers any of these:

- padding declared above 24 stored bits,
- a limit with no value,
- a range in the wrong order for the photometric interpretation,
- the comment's claim at `:1387` to `:1389` that "a stored window still
  applies" when the padding is unreadable.

**Failure scenario.** A later edit drops the 24-bit refusal, and a 32-bit
padded instance is compared in inexact `f32` without any test going red.

**Fix.** Add three small fixtures to `remote_independent.rs`:
- a 32-bit padded windowless instance, which refuses,
- the same instance with a stored window, which decodes with `window_source`
  0 at the stored pair,
- a limit without a value, which refuses.

**S3. The no-padding decoy value in two fixture comments is wrong.**
`crates/ocelli-wasm/tests/remote_independent.rs:1250` to `:1252` and
`examples/folder-viewer/tests/remote_route.rs:61` to `:63`.
Both comments say an unpadded window would be "centre 74.9998779296875 and
width 147.999755859375".

With 149 counted values, 1 to 149, the ranks are:
- low: `149.div_ceil(100) = 2`, so the low percentile is 2, not 1,
- high: `(99 * 149).div_ceil(100) = 148`, so the high percentile is 148.

The margin then moves them to 2.0000038146972656 (`0x40000010`) and
147.999755859375 (`0x4313FFF0`). That gives width 145.999755859375
(`0x4311FFF0`) and centre 74.9998779296875 (`0x4295FFF0`).

Two independent checks agree:
- My emulation reproduces those bits.
- A temporary cross-route test on the same fixture with `0028,0120` and
  `0028,0121` removed was green against `0x4311FFF0` and `0x4295FFF0` on both
  routes. The mutation that drops the padding pass-through also reads centre
  `1117126640 = 0x4295FFF0`.

The centre in the comment is right and the width is wrong by exactly 2. It is
a comment, not an assertion, but it is a hand-computed failure value in a
pixel fixture, and per section 27.3 those are what a reviewer checks against.

**Fix.** Change both comments to "low percentile 2, high 148, centre
74.9998779296875, width 145.999755859375".

## Nitpicks

**N1. The palette fixture's two comments disagree on the entry count.**
`crates/ocelli-wasm/tests/remote_independent.rs:1206` says "The descriptors
declare six entries". The descriptors are `[12, 0, 8]`, and the builder
comment at `:1016` correctly says twelve. Twelve is what makes the slope 2
decoy entry 10 exist. Fix: say twelve.

**N2. The Palette LUT Data elements are written as OB.**
`crates/ocelli-wasm/tests/remote_independent.rs:1046` to `:1048`.
The data dictionary gives (0028,1201) to (0028,1203) as OW. The byte packing,
one byte per 8-bit entry, does match C.7.6.3.1.5's "equivalent to 8 bits
allocated", and the parser accepts the OB form. A comment saying that OB is
deliberate, or OW with the same bytes, would stop a later reader from
"fixing" the packing.

**N3. AC19 checks the bytes with its own copy of the quantizer.**
`crates/ocelli-wasm/tests/remote_independent.rs:1186` to `:1199`.
The test scans for the largest code at or below `display + 0.5` instead of
calling `ocelli_render::colour::display_index` (`crates/ocelli-render/src/colour.rs:554`).
Calling it is likely kept out of the decode graph on purpose. As a result, a
change to `display_index` does not turn this fixture red. The browser pixel
read the row names, which is still to do, is what covers it. Say so in the
test comment.

## Verified clean

### Hand-computed values

How I checked them: I worked each value by hand from PS3.3, then emulated
it in numpy `float32`, operation by operation, in my scratch directory. Each
f32 step is rounded explicitly, `next_up` and `next_down` are
`np.nextafter`, and the bit patterns come from `.view(uint32)`. Every number
below is mine and the test asserts the same value.

**AC16**, auto window, PS3.3 C.11.2.1.3.2 and the plan's nearest-rank and
margin rule.
- The stored zero is left out, so 99 values are counted. The ranks are 1 and
  99, so the percentiles are 1.0 and 99.0.
- 16 steps up from 1.0 is 1 + 16 x 2^-23 = 1.0000019073486328 (`0x3f800010`).
- 16 steps down from 99 is 99 - 16 x 2^-17 = 98.9998779296875 (`0x42c5fff0`).
- The difference is 98 - 16.25 ulp in [64, 128). It rounds to 98 - 16 ulp =
  97.9998779296875 (`0x42C3FFF0`).
- The centre is 1.0000019 + 48.99993896484375, which is exactly 50 - 15.5
  ulp in [32, 64). Round half to even gives the even mantissa, `0x4247FFF0`
  = 49.99993896484375.
- I emulated the four-point LINEAR_EXACT check from 18.2's transcribed
  formula, matching `lut.rs:821` to `:830`. It passes at the first width, so
  the search returns the first pair.

**Padding row**, C.7.5.1.1.2. The range 100 to 149 is inclusive, and for
MONOCHROME2 the value is at most the limit. With the stored zero and the
range left out, the counted set is 1 to 99, so AC16's window is the right
expected value and the two fixtures share it.

**AC19**, SIGMOID per HLD 18.2, `y = 255 / (1 + exp(-4 (x - 40) / 400))`.

| Input | y | Byte, `floor(y + 0.5)` |
|---|---|---|
| -160 | 30.3967 | 30 |
| -60 | 68.5801 | 69 |
| 40 | 127.5, exact | 128 |
| 240 | 224.6033 | 225 |

That matches the row's 30, 69, 128, 225. At the same inputs, C.11.2.1.2
LINEAR gives 0, 63.91, 127.82 and 255, and C.11.2.1.3.2 LINEAR_EXACT gives
0, 63.75, 127.5 and 255. Both are distinct from SIGMOID. The -160
LINEAR_EXACT value 0 against 18.3's table entry 1.594 is deviation D-13,
already registered. The record fields check out: centre `0x42200000` = 40,
width `0x43C80000` = 400, `window_fn` 2, `window_source` 0, index 0.

**AC21**, C.7.6.3.1.5. The descriptor is 12 entries, first mapped input 0
and 8 bits. Stored index 2 reads (200, 100, 0) and stored index 5 reads
(0, 50, 250). Under slope 2, the decoy modality indices 4 and 10 read
(0, 0, 0).

### Padding fix against the local route

- The remote route reads padding the same way as `value.rs:158` to `:176`
  (`stored_padding`) plus `preview.rs:1607` to `:1630`
  (`stored_range` and `exact_bound`). Both call `read_padding` with the same
  photometric and signed arguments, apply the same 24 stored-bit refusal and
  the same `i16`-then-`u16` lossless `f32::from` bounds, and use the limit
  when present and the value otherwise.
- The local route checks the bit count before the range conversion and the
  remote route checks it after. The same set of inputs refuses either way.
- The diff adds no `as` cast and no rounding decision. `EXACT_STORED_BITS`
  is `u16` here against the local `u8`, compared with the `u16`
  `bits_stored`, so it is consistent.
- The padding is read from the same top-level `MetadataSet`. Pixel Padding
  Value is a General Equipment attribute, not a per-frame one, so reading it
  once per instance is correct.
- A colour instance's padding result is carried and never raised, because
  only the monochrome automatic-window branch reads it.

**Cross-route agreement.**
- Padded instance: the new test is green. Both routes give `0x4247FFF0` and
  `0x42C3FFF0`.
- Unpadded instance: a temporary copy of that test without the padding
  elements was green, both routes `0x4295FFF0` and `0x4311FFF0`. I deleted
  the copy afterwards.

### Mutations

Each mutation was applied, run, and restored with `git checkout`.

| Mutation | Result |
|---|---|
| Padding pass-through replaced with `None` (`remote.rs:1119`) | Red: the padding fixture and the cross-route test, centre `0x4295FFF0` |
| Padding limit ignored (`Some(_) => low`) | Red: the padding fixture |
| SIGMOID record code mapped to `WINDOW_FN_LINEAR` (`remote.rs:1852`) | Red: `window_fn` 0 against 2 |
| SIGMOID exponent constant -4.0 changed to -3.0 (`lut.rs:835`) | Red: byte 47 against 30 at -160 |
| Palette green entries 2 and 5 swapped in the fixture | Red: channel 1 |
| Stored indices 2 and 5 swapped | Red: channel 0 |
| Production palette indexed by `stored * 2.0`, the modality decoy (`color.rs:210`) | Red: channel 0 reads 0 |
| AC16 low rank `+ 1` (`auto_window.rs:415`) | Red: the AC16 and padding fixtures |
| AC16 high rank `- 1` (`auto_window.rs:416`) | Red: the AC16 and padding fixtures |
| 24-bit refusal loosened | Survived. This is S2. |

### Size

`bin/ocelli.sh gate wasm` was red with exactly one problem: "decode size
record carries no gzip figure". The four modules measured:

| Module | Size (bytes) | Baseline | Ceiling |
|---|---|---|---|
| decode | 2,411,769 | 2,410,896 | 2,531,440 |
| render | 2,216,647 | | 2,317,649 |
| video | 3,087,206 | | 3,090,962 |
| mpeg2 | 3,177,941 | | 3,336,838 |

All four are under their raw ceilings, and the path scan found zero hits.
`ci/wasm-decode-size.json` is untouched by this commit and was last written
in S48. I ran no accept.

For the coordinator, outside this slice: the video module is 3,756 bytes
under its ceiling.

### Commands

All of these were green:
- `cargo test -p ocelli-wasm --no-default-features --features decode-worker`
  (20, 0, 14, 2, 8 and 0 tests)
- `cargo test -p ocelli-folder-viewer --test remote_route` (1)
- `cargo clippy -p ocelli-wasm --no-default-features --features decode-worker --all-targets -- -D warnings`
- `cargo clippy -p ocelli-folder-viewer --all-targets -- -D warnings`
- `cargo check -p ocelli-wasm --target wasm32-unknown-unknown --no-default-features --features decode-worker`
- `rustfmt --check --edition 2024` on the three changed `.rs` files
- `bin/ocelli.sh gate docs`
- `python3 scripts/prose_check.py` (2006 files clean)

I deleted `target-f202rev`. The checkout is clean apart from this report.

F-202 slice R1, pass 1: 0 defects, 3 smells, 3 nitpicks.

**Verdict: not clean, another pass is needed.** Every expected value
asserted in the slice reproduces from PS3.3 and HLD 18.2, the padding
pass-through matches the local route for every readable range, and every
asked-for mutation goes red. The smells are the scope of a padding refusal,
the untested refusal branches, and a wrong width in a decoy comment.
