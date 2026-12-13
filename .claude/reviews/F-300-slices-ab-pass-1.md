# F-300 review, slices A and B, pass 1

**Reviewed**: staged change set against HEAD `7672a206`, staged tree `7d9770812b6ae8a21b21d6bc1050091df095c51c`. Scope is slices A and B of `.claude/plans/F-300-design.md`: `crates/ocelli-pixel/src/range_window.rs` and its fixtures (AC1, AC2), and `frame_modality_lut` and `frame_voi_lut` in `crates/ocelli-dicom` with the shared `modality_lut_item` and `voi_lut_item` helpers. No unstaged paths were reviewed. Mutations and challenge tests ran in a private `git worktree` under the reviewer scratch directory with the staged patch applied, never in the canonical worktree.
**Author / reviewer**: author is the F-300 implementer agent. Reviewer is an independent Claude Opus 5.5 subagent that wrote none of the plan or code.
**Result**: 3 defects, 1 smell, 0 nitpicks

## Acceptance challenged

- **AC1 recomputed from PS3.3 C.11.1 and C.11.2.1.3.2.** Modality `[-1024, -924, 3070, 3071]`, `w = 3071 + 1024 = 4095`, `c = -1024 + 2047.5 = 1023.5`. LINEAR_EXACT at 0 to 255: `-1024 <= 1023.5 - 2047.5` clamps to 0. `-924` gives `(-1947.5 / 4095 + 0.5) * 255 = 100 / 4095 * 255 = 6.2271062`. `3070` gives `4094 / 4095 * 255 = 254.9377289`. `3071 > 3071` is false, the else arm gives 255. LINEAR (C.11.2.1.2) at the same pair, `c' = 1023`, `w' = 4094`: `-924` gives `100 / 4094 * 255 = 6.2286272`, upper bound `1023 + 2047 = 3070`, so `3070` takes the else arm and gives exactly 255. Every fixture value agrees.
- **AC2 recomputed.** Slope -2, intercept 100 over `[0, 10]` gives `[100, 80]`, `w = 20`, `c = 90`. 80 clamps to 0 and 100 takes the else arm to 255. Agrees. The Modality LUT fixture (descriptor 4, 0, 16, data `[0, 100, 200, 300]`, stored `[1, 3]`) gives `[100, 300]`, `w = 200`, `c = 200`. Agrees. `3e38 * 2` and `3e38 - (-3e38)` both exceed `f32::MAX = 3.4028e38`, so both NonFinite rows are right.
- **Slice B fixtures recomputed from C.11.1.1.1 and C.11.2.1.1.** Descriptor `[4, 2, 16]`: inputs 2 to 5, stored `[0, 2, 3, 5, 7]` gives `[10, 10, 20, 40, 40]`. Raw `0xFFFE` is -2 as SS and 65534 as US, so stored -1 is entry 1 (20) signed and below the first input (10) unsigned. VOI frame 0, unsigned pixels with intercept -1024: input signed, first mapped -2, modality `[-3 .. 2]` gives `[0, 0, 85, 170, 255, 255]`. Frame 1, intercept 0: first mapped 65534, so -1 gives 0 and 65535 gives 85. All agree.
- **Challenge, the centre rounding (brief item 2).** The plan (line 233) computes `center = min + width / 2` in `f64` and narrows once. The code computes it in `f32`. A random search over 60,000 frames, 8 to 16 bits, signed and unsigned, six slope and intercept classes (CT integer, negative integer slope, PET fractional slope 1e-4 to 1e2 with and without intercept, MR fractional, fractional both), DS values rounded to 7 significant digits, gives the results in D1. Width was identical to the `f64`-narrowed width in all 60,000. The `f32` centre was never different for the integer classes and differed in 5,970 of about 40,000 fractional-slope frames.
- **Challenge, untested cases through the public resolvers.** Descriptor first value 0 with 65,536 entries resolves to `entry_count() == 65536` and `declared_entry_count() == 0`, and a declared 65,535 with 65,536 values refuses `Attribute`. Signed pixels with no rescale read `0xFFFE` as -2, unsigned as 65534. Signed pixels with a Modality LUT Sequence read the VOI descriptor's `0xFFFE` as 65534, C.11.2.1.1. A two-item VOI LUT Sequence returns the first. All four passed on the staged code, which is why the two mutation survivors are a smell and not a defect.
- **Challenge, a real Part 10 zero-length sequence.** A pydicom file with zero-length `VOILUTSequence` and `ModalityLUTSequence`, parsed through `parse_part10` and `project_metadata`, gives `frame_modality_lut` and `frame_voi_lut` both `Err(Attribute)` while `frame_has_modality_lut_sequence` gives `Ok(true)`. See D3.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `bin/ocelli.sh check ocelli-pixel` | staged patch in private worktree | now | 0 |
| `bin/ocelli.sh check ocelli-dicom` | same | now | 0 |
| `cargo test -p ocelli-pixel --test range_window` | same | now | 0, 7 passed |
| `cargo test -p ocelli-dicom --test frame_presentation --test frame_open --lib` | same | now | 0, 17, 39 and 45 passed |
| Mutation `LinearExact` to `Linear` in `RangeWindow::transform` | same | now | red, 1 failed (`ac1_range_window_draws_linear_exact`), restored |
| Mutation `width = max - min + 1` | same | now | red, 5 failed, restored |
| Mutation extremes over stored values instead of `modality.apply` | same | now | red, 5 failed, restored |
| Mutation `width <= 0.0` to `width < 0.0` | same | now | red, 1 failed, restored |
| Mutation `center: max - width / 2.0` | same | now | **green**, 7 passed. No fixture pins the centre's rounding, see D1 |
| Mutation `voi_input_is_signed` returns true after a Modality LUT | `frame_open.rs` shared helper | now | red, `a_modality_lut_keeps_the_voi_descriptor_unsigned`, restored |
| Mutation `voi_lut_item` passes `signed` instead of `second_is_signed` | same | now | red, `a_ct_voi_lut_reads_a_negative_first_input`, restored |
| Mutation intercept sign dropped from `voi_input_is_signed` | same | now | red, same test, restored |
| Mutation `modality_lut_item` reads the descriptor unsigned | same | now | red, `an_ss_modality_descriptor_sign_extends_only_the_second_value`, restored |
| Mutation empty sequence returns `Ok(None)` | `optional_lut` | now | red, `an_unusable_lut_item_is_an_attribute_refusal`, restored |
| Mutation `items.first()` to `items.last()` | `optional_lut` | now | **green** in all three binaries, see S1 |
| Mutation absent rescale returns unsigned regardless of Pixel Representation | `voi_input_is_signed` | now | **green** in all three binaries, see S1 |
| Random centre search, 60,000 frames, release build against the staged `ocelli-pixel` | scratch crate `review-F-300-p1/rw` | now | see D1 and D2 |
| Fix candidate `center: min.midpoint(max)` | private worktree | now | tests 7 passed, `cargo clippy -p ocelli-pixel --all-targets -D warnings` clean, `wasm32-unknown-unknown` build clean |
| Reviewer challenge tests, five, appended to a private copy of `tests/frame_presentation.rs` | private worktree | now | 5 passed, observations above, then removed |
| `git diff --cached` scan for `as` casts and `#[allow` | canonical index | now | none in production or test code |

## Defects

### D1, the range window centre is not the plan's correctly rounded value and output bytes move

**Where**: `crates/ocelli-pixel/src/range_window.rs:119`, `center: min + width / 2.0` in `f32`.
**What**: The approved plan (`.claude/plans/F-300-design.md:233`) computes the centre in `f64` from the two `f32` extremes and narrows once, which is the correctly rounded midpoint. The code rounds twice, once in `max - min` and again in the addition. When `max - min` is inexact in `f32`, which happens whenever the extremes are fractional and of mixed sign or magnitude, the centre lands up to half an ulp of the width away, not one ulp of the centre. In the 60,000-frame search the `f32` centre differed from the `f64`-narrowed centre in 5,970 frames (about 15% of the fractional-slope frames, none of the integer CT or integer-slope frames), by up to 4,096 ulps of the centre. 1,964 of those frames had at least one stored value whose byte changed after LINEAR_EXACT and `display_index` at 0 to 255, 6,495 bytes in total. Concrete case: 10-bit signed stored `[-467, 501]`, slope 3.933984, intercept 0. The `f32` extremes are -1837.1705 (`0xc4e5a575`) and 1970.926 (`0x44f65da2`). The exact midpoint is 66.87774658203125, which is an `f32` (`0x4285c168`). The code gives 66.8778076171875 (`0x4285c170`), 8 ulps away. Stored 17 then draws byte 127 under the code and byte 128 under the correctly rounded centre. The JS-double evaluation of the same frame gives exactly 127.5, which rounds to 128.
**Why it is wrong**: an unapproved departure from the approved plan's rounding decision in pixel arithmetic, which CLAUDE.md lists among what a human must check ("every rounding decision"). The implementer's claim that the centre "can differ by one rounding in rare cases" understates it: about one fractional-slope frame in seven, and many ulps of the centre. On parity, against an all-double evaluation of the same frames (what the incumbent and cornerstone3D compute), the `f32` centre mismatched 88,231 of 72.7M sampled bytes and the `f64` centre 87,018. Both are dominated by stage 1's existing `f32` rescale, so the parity gain is small, but the departure is measurably worse and not better, which is the bar for a departure.
**Fix**: `center: min.midpoint(max)`. `f32::midpoint` is in `core`, stable since 1.85 (toolchain 1.97.1), overflow-safe, correctly rounded, and needs no cast and no `allow`. It equalled `(f64::from(min) + f64::from(max)) / 2.0` narrowed, bit for bit, in all 60,000 frames. No checked `f64` to `f32` helper exists in `ocelli-core` or `ocelli-pixel` (the one in `ocelli-viewport::view::f32_from_f64` is downstream and unusable here), so `midpoint` is the cheap route. Width is unchanged.
**Scope and regression**: every frame that takes the range window with a fractional rescale, from slice C onward. Smallest regression: the case above as a fixture asserting `center.to_bits() == 0x4285c168`, derived from the exact midpoint of the two `f32` extremes, which also kills the surviving `max - width / 2.0` mutation. The rounding paragraph at `:73-81` must then describe `midpoint`.

### D2, the endpoint claim is false for fractional extremes

**Where**: `crates/ocelli-pixel/src/range_window.rs:22-24`, and the test module header `crates/ocelli-pixel/tests/range_window.rs:13-17`.
**What**: Both say `c - w/2` is `min` and `c + w/2` is `max`, so the minimum draws `ymin` through the clamp arm and the maximum draws `ymax`. That holds for AC1 and AC2's integer extremes but not in general. In the search, `fl32(c - w/2) != min` in 13,721 of 60,000 frames and `fl32(c + w/2) != max` in 11,686. The maximum drew something other than exactly 255.0 in 9,717. The byte stayed 0 and 255 except in 106 frames, all a narrow window at a large offset, for example stored `[110, 119]`, slope 6.134611e-4, intercept -2349, where the maximum draws 249.46. The `midpoint` fix does not change this (16,176 and 9,197 with the correctly rounded centre). `AutoWindow` meets the same problem by searching for a pair whose endpoints draw exact `ymin` and `ymax`, `auto_window.rs:509-512`. `RangeWindow` does not.
**Why it is wrong**: microscope section 3, a claim in prose that is false. A later reader will take the endpoint guarantee as proved.
**Evidence**: the search counters above.
**Scope and regression**: prose only for realistic frames. The smallest fix is to state the guarantee for exactly representable extremes and that the bytes are 0 and 255 at realistic widths, or to delete the sentence. Whether the narrow-window-at-large-offset case deserves `AutoWindow`'s endpoint search is a question for the lead, not a finding here.

### D3, "Ok(None) when the sequence is absent or zero-length" is false for a real file

**Where**: `crates/ocelli-dicom/src/frame_open.rs:884` and `:907`.
**What**: A zero-length `ModalityLUTSequence` or `VOILUTSequence` in a real Part 10 file parses as `MetadataValue::Sequence` with no items (`metadata.rs:272-279`), and `optional_lut` refuses it (`frame_open.rs:1324-1326`). Executed: both public resolvers return `Err(Attribute)` on such a file. The public docs in `frame_presentation.rs` say this correctly ("when a present sequence holds no item"). The two crate-private docs say the opposite.
**Why it is wrong**: microscope section 3. Slice C's implementer reads these helpers and may assume an empty sequence falls through to the window pair. Refusing is defensible, since PS3.3 C.11.2 and C.11.1 make both sequences Type 1C, so a present one needs an item.
**Scope and regression**: prose only, behaviour is unchanged from `open_frame`. Fix the two sentences to "absent, or present with an empty element value", or name the refusal.

## Smells

### S1, two documented behaviours of the new public `frame_voi_lut` are unpinned

**Where**: `crates/ocelli-dicom/src/frame_presentation.rs:376-380` documents "the first item selected" and "the pixel representation when no rescale is declared". The code is `frame_open.rs:1324` and `:1302-1304`.
**What**: Mutating `items.first()` to `items.last()`, and making the no-rescale branch return unsigned regardless of Pixel Representation, both leave every `ocelli-dicom` test green (lib 45, `frame_open` 39, `frame_presentation` 17). The behaviour is correct today, which the reviewer challenge tests confirmed.
**Mechanism**: slice C ships `frame_voi_lut` across the wire. PS3.3 C.11.2.1.2.2 allows several VOI LUT items as alternative views, so a multi-item file is real and a later change to item selection would pass the suite. A signed MR or PET frame with no rescale and a VOI LUT whose first mapped value is negative would read 65534 instead of -2 and shift the whole table, a quietly wrong pixel.
**Smallest regression**: two fixtures through `frame_voi_lut`: a two-item VOI LUT Sequence returning the first item's data, and Pixel Representation 1 with no rescale reading descriptor `[4, 0xFFFE, 8]` as first mapped -2, with Pixel Representation 0 reading 65534 (C.11.2.1.1).

## Nitpicks

None.

## Verified clean

- **`as` casts and `allow` attributes**: none in the staged diff, production or test.
- **LINEAR_EXACT boundaries**: `transform` routes through `VoiTransform::new` and `apply_window` (`lut.rs:821-831`), `<=` low and `>` high. No arithmetic is added.
- **`RangeWindow::transform` (brief item 5)**: it is a constructor over `VoiTransform::new` that fixes the function to LINEAR_EXACT. It adds no LUT arithmetic, so HLD section 18's one-copy rule holds. It has the same shape and body as `AutoWindow::transform` (`auto_window.rs:152`), the existing precedent. Not a second route.
- **`open_frame` byte-identical (brief item 3)**: `modality_of` calls `modality_lut_item`, which is the same `optional_lut` call with the same arguments. `window_of` calls `voi_lut_item`, which reads slope, intercept and Modality LUT presence in the same order with the same errors before the same `optional_lut` call. Four mutations of the shared helpers each turned an existing `open_frame` test red, so the sharing is observed and not only read.
- **Modality signedness**: the descriptor's second value follows Pixel Representation, C.11.1.1.1, tested both ways. **VOI signedness**: unsigned after a Modality LUT Sequence, signed for a negative intercept, C.11.2.1.1, both mutation-killed. The no-rescale branch is correct but unpinned (S1).
- **Descriptor 0 means 65,536** through `frame_voi_lut`, and a count that disagrees with the data refuses. Bits per entry 12 refuses. A missing LUT Data refuses. An empty item list refuses.
- **Refusals**: Empty, NaN, infinity, a modality value that overflows, a width that overflows, a constant frame and a zero slope all refuse with the right variant. Negative zero against zero gives width 0 and `Constant`.
- **Fixture provenance**: every expected value in both test files was recomputed above from PS3.3 rather than from the code, and each cites its section.
- **Prose**: no em-dash and no prose semicolon in added comments.

## Limitations and handoff

- Slices C to H are out of scope, including the wire, `accept_voi_lut`, the byte scaling in `colour.rs` and every TypeScript AC.
- `docs/lld/pixel-pipeline.md` and `docs/lld/frame-open.md` are not yet updated for `range_window` and the two resolvers. The plan schedules that and it was not judged here. `README.md`, `use.html` and `more.html` are not touched by slices A and B and were not checked.
- The centre search is random, 60,000 frames with seed `0x9E3779B97F4A7C15`, not exhaustive. Pixel values were all stored values between the extremes for frames whose centres differed, and a stride of up to 512 for the parity comparison. The all-double reference is a Rust `f64` evaluation standing in for JS doubles, not a cornerstone3D run.
- No gate ran. The known `gate guards` DECODE_EXPORTS line was not re-examined.
- Next owner: the F-300 implementer, for D1 to D3 and S1, then pass 2.
