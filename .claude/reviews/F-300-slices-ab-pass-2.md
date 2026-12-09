# F-300 review, slices A and B, pass 2

**Reviewed**: staged change set against HEAD `7672a206`, staged tree `9b3390d30f401fbc81ce78dc73f80373d5a27027`. Scope is slices A and B and the remediation of pass 1's D1, D2, D3 and S1, plus the lead's decisions on the endpoint guarantee and the adjacent-extremes Constant. No unstaged paths were reviewed. Mutations, the measurement and the adversarial fuzz ran in a private `git worktree` under the reviewer scratch directory with the staged patch applied, removed afterwards. The canonical index was not touched.
**Author / reviewer**: author is the F-300 implementer agent. Reviewer is the independent Claude Opus 5.5 subagent that wrote pass 1 and none of the code or plan.
**Result**: 1 defect, 0 smells, 2 nitpicks

## Acceptance challenged

- **Pass 1 D1, the centre.** `range_window.rs` now uses `min.midpoint(max)`. In the 60,000-frame rerun the returned centre equalled `vmin.midpoint(vmax)` bit for bit on every formed frame. The new fixture's numbers recompute: `(1970.926025390625 - 1837.1705322265625) / 2 = 66.87774658203125`, which is `0x4285c168`, and the twice-rounded `-1837.1705322265625 + 3808.0966796875 / 2 = 66.8778076171875`. Both `min + width / 2` and `max - width / 2` now turn the fixture red. **Closed.**
- **Pass 1 D2, the endpoints, now a guarantee by the lead's decision.** The search makes it true by execution, see the measurement below. The two new fixtures go red when the search is removed, when only the maximum or only the minimum is checked, and when the search widens instead of narrows. **Closed.**
- **Pass 1 D3.** The two crate-private docs now name `MetadataValue::Empty` and the Type 1C refusal, and agree with what a real Part 10 zero-length SQ does. The new test builds the file through `long_le` and `part10`, which is the path I exercised with pydicom in pass 1. Making an empty item list return `Ok(None)` turns it red, along with `an_unusable_lut_item_is_an_attribute_refusal`. **Closed.**
- **Pass 1 S1.** `items.first()` to `items.last()` now turns `frame_voi_lut_selects_the_first_item` red. The no-rescale branch returning `false`, and separately returning `true`, both turn `frame_voi_lut_without_rescale_follows_pixel_representation` red. Values recomputed from C.11.2.1.1: signed first mapped -2, so -1 is entry 1, 85. Unsigned first mapped 65534, so -1 draws entry 0, 0. **Closed.**
- **Challenge, the adjacent-extremes boundary.** Changing the guard from `min.next_up()` to `min.next_up().next_up()`, which is AutoWindow's actual rule, leaves all 11 range window tests green. See D1.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `bin/ocelli.sh check ocelli-pixel` | staged patch, private worktree | now | 0 |
| `bin/ocelli.sh check ocelli-dicom` | same | now | 0 |
| `cargo test -p ocelli-pixel`, every target | same | now | 0, includes the unchanged AutoWindow suites (52 lib, 32, 5 and the rest) |
| 60,000-frame measurement, seed `0x9E3779B97F4A7C15`, same six slope and intercept classes as pass 1 | scratch crate against the staged `ocelli-pixel` | now | 59,943 formed, 1 Constant (adjacent extremes), 0 Constant at a gap of two or more units, 0 other errors |
| same, endpoints | same | now | **0** frames where min is not exactly 0.0 or max not exactly 255.0, against 12,194 for the unnarrowed pass 1 window |
| same, narrowing | same | now | 12,194 frames narrowed, none in the integer CT or integer-slope classes. 6,949 by one width ulp, the tail to 2^21 width ulps, 174 frames by more than 0.1% of the width |
| same, interior bytes against the plan's `LINEAR_EXACT((min+max)/2, max-min)` evaluated in `f64` over the `f32` modality values | 25,258,506 interior samples | now | new 54,363 mismatches, unnarrowed 55,255. New against unnarrowed 9,585 |
| same, all bytes against an all-double evaluation from the DS values | 72.7M samples | now | new 84,139, unnarrowed 83,279 |
| same, interior display shift caused by the narrowing | same | now | under 1e-3 for 2,931,809 samples, 1e-3 to 0.1 for 240,515, 0.1 to 1 for 16,262, 1 or more for 620. The maximum is 25.5, on a frame whose range holds about 20 representable `f32` values (stored `[110, 119]`, slope 6.134611e-4, intercept -2349) |
| same, the search against the smallest passing narrowing, found by scanning every `f32` width downward from `max - min` | every stored value of each frame | now | 2,651 frames narrowed more than the minimum, by at most 1.98 times. Extra interior display shift at most 1.2e-3, 321 bytes changed in total. See N1 |
| Adversarial fuzz, identity modality, about 1.6M pairs: random bases with gaps of 2 to 65 units and 2^k units, every binade boundary from 2^-149 to 2^127 with 2 to 23 unit gaps both signs, within 2,000 units of `±f32::MAX`, `±f32::MAX / 2` and `±1.7e38` straddles, every subnormal pair straddling zero up to 300 units each side, 400,000 random sign-straddling pairs, 400,000 subnormal and tiny pairs | same | now | **0 search failures**, 0 endpoint misses. 59 NonFinite, all straddles whose width overflows. Every Constant was an adjacent pair |
| Mutation `min + width / 2.0` and `max - width / 2.0` for the centre | range_window.rs | now | red, `centre_is_the_correctly_rounded_midpoint_of_the_extremes`, restored |
| Mutation search removed | same | now | red, two fixtures, restored |
| Mutation only max checked, then only min checked | same | now | red, one fixture each, restored |
| Mutation `Search::Widen` | same | now | red, two fixtures, restored |
| Mutation adjacency guard removed | same | now | red, `adjacent_extremes_are_constant`, restored |
| Mutation adjacency guard at two units | same | now | **green**, see D1 |
| Mutation a failed search returns the unnarrowed window | same | now | green, expected, because the fuzz found no failing input |
| Mutation empty sequence returns `Ok(None)`, `items.last()`, no-rescale branch `false`, then `true` | frame_open.rs | now | each red, restored, `cmp` with the backup equal |
| `git diff --cached -- crates/ocelli-pixel/src/auto_window.rs` | canonical index | now | five lines, each only `fn`, `const` or `enum` to `pub(crate)`. No test file under `auto_window` in the diff |

## Defects

### D1, the adjacent-extremes rule is described as AutoWindow's, which it is not, and its boundary is unpinned

**Where**: `crates/ocelli-pixel/src/range_window.rs:45-47` ("the adjacent-pair rule `crate::AutoWindow`'s Constant basis applies"), `:136` ("AutoWindow's rule"), and `crates/ocelli-pixel/tests/range_window.rs:291` ("matching AutoWindow's adjacent-pair rule").
**What**: AutoWindow's rule at `auto_window.rs:478-487` is `high <= low.next_up().next_up()`, which its comment states as "fewer than three f32 units apart". The range window refuses only the adjacent pair, `max <= min.next_up()`. A pair two units apart gets a window from `range_window` and the Constant basis from AutoWindow. The lead's decision cites those lines, so either the code does not match the lead's intent or the prose does not describe the code. No fixture holds a two-unit pair, so changing the guard to AutoWindow's two-step form passes all 11 tests.
**Why it is wrong**: microscope section 3, a claim in prose that is false, and section 2, a boundary no test fixes.
**Evidence**: the `two_unit_guard` mutation above. The fuzz shows a two-unit pair always forms a valid window that draws exact 0.0 and 255.0, so the adjacent-only rule is safe if the lead wants it. The doc's argument that a gap of two or more units leaves the midpoint strictly between the extremes also holds across a binade boundary: the exact midpoint is nearer the middle `f32` than either end.
**Scope and regression**: the lead decides which rule is meant. If adjacent only, change the three sentences to say it is narrower than AutoWindow's fewer-than-three-units rule and add a fixture where a two-unit pair, for example `0x45000000` and `0x45000002`, forms a window drawing exact 0.0 and 255.0. If AutoWindow's rule, change the guard and add that pair as a Constant row.

## Smells

None.

## Nitpicks

- **N1, the search overshoots the smallest narrowing.** The reused doubling search narrows up to 1.98 times more than the endpoint guarantee needs. Measured cost beyond the minimum: at most 1.2e-3 of 255 in display, 321 interior bytes over 2,651 frames, with every stored value enumerated. The interior shift that remains, up to 25.5 on frames holding about 20 representable values, is what the endpoint guarantee itself costs, because the smallest passing width gives the same shift to within 1.2e-3. This follows the AutoWindow search policy the lead amended on 2026-11-06, so it is not blocking.
- **N2**, `crates/ocelli-pixel/src/auto_window.rs:660`. `Search::Narrow` is still documented as "for the Percentile window" and now also serves the range window.

## Verified clean

- **AutoWindow unchanged in behaviour.** Only visibility changed, five items to `pub(crate)`. No body, constant value or test changed, and the full `ocelli-pixel` suite including the AutoWindow tests passes.
- **The search cannot be made to fail** on about 1.6M adversarial pairs or the 60,000 realistic frames. The doc's "not reachable in practice" is supported by measurement and by the midpoint argument. Mapping a failure to Constant rather than an unchecked window is the safe direction.
- **Interior agreement with the plan's values improved.** Against the plan's `f64` `LINEAR_EXACT((min+max)/2, max-min)` the narrowed window mismatches fewer interior bytes than the unnarrowed one (54,363 against 55,255). Against an all-double evaluation from the DS strings it mismatches slightly more (84,139 against 83,279). In both comparisons stage 1's `f32` rescale is the dominant source.
- **No `as` cast and no `allow`** in the staged diff. `f32::next_up` and `f32::midpoint` are stable `core` methods on the pinned 1.97.1.
- **New fixture values** recomputed for the centre fixture and the adjacent-pair fixture (`0x45000001` and `0x45000002` differ by 2^-12, their exact midpoint 2048.0003662109375 is a tie that rounds to the even `0x45000002`). The two endpoint fixtures' bit patterns come from the `f32` evaluation of C.11.1 that they state, and each one is mutation-killed.
- Every pass 1 check that the remediation did not touch still holds: `open_frame` behaves as before, the signedness rules, descriptor 0 meaning 65,536, the refusals.

## Limitations and handoff

- Slices C to H are out of scope. Neither the window record code 2 mapping for Constant nor the remote route is exercised here.
- The fuzz uses the identity modality, so it tests the search over arbitrary `f32` extremes and not a rescale's reachable set. The 60,000-frame run covers realistic rescales.
- The all-double reference is a Rust `f64` evaluation, not a cornerstone3D or incumbent run.
- No gate ran.
- Next owner: the lead for D1's choice of rule, then the implementer, then pass 3.
