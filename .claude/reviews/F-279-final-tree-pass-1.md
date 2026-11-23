# F-279 review, final tree pass 1

**Reviewed**: `sprint/s48` HEAD `57008d7d`, story material landed in the integration commit `11ff810a`, located through the plan's file list. Read on HEAD:
- `examples/folder-viewer/src/measure.rs` 516 to 670, the region extent and `colour_extent`.
- `examples/folder-viewer/src/colour.rs` 78 to 200, `read_profile` and its tests.
- `crates/ocelli-dicom/src/frame_open.rs` 512 to 524, `icc_profile_element`.
- `crates/ocelli-pixel/src/color.rs`: the `icc_depths` field at 566, `with_icc` at 1045 to 1077, the palette arm at 1325 to 1350 and the AC6 tests at 1795 to 1866.
- `crates/ocelli-cache/src/image.rs`, `ShapeError`, `ShapeRejection` and `DecodedFrame::new`.
- `crates/ocelli-wasm/src/session.rs` 376 to 416, `commit_current_frame`.
- `tools/oracle/src/produce_current.rs` and `examples/example-server/src/tilt.rs`.
- In page.html, `applyRegion` (8751 to 8792), `NO_WINDOW` (1283) and the `copyWindow` override branch.
- The tests: `tests/colour_region.rs`, `crates/ocelli-cache/tests/shape.rs`, `crates/ocelli-wasm/tests/committed_shape_independent.rs`, colour.mjs 294 to 337 and the window.mjs controls.
- The README region paragraph (482 to 505) and use.html 798.

Unstaged paths present during the pass and not part of this review: `docs/sprints/CURRENT_SPRINT.md` and `examples/folder-viewer/src/render-worker.js`, both modified by another participant.
**Author / reviewer**: story authored by GLM and Codex slices, per the earlier review records. Reviewer is an independent Claude microscope pass in a fresh context. It wrote none of the story material.
**Result**: 0 defects, 0 smells, 3 nitpicks

## Acceptance challenged

- **AC2 arithmetic, re-derived by hand without the implementation.**
  - Rec. 709 luminance: `0.2126*10 + 0.7152*20 + 0.0722*30 = 18.596` and `0.2126*200 + 0.7152*100 + 0.0722*50 = 117.65`.
  - Mid-span window: centre 68.123, width 99.054.
  - PS3.3 C.11.2.1.2.1 LINEAR, `((x - 67.623)/98.054 + 0.5) * 255`, clamped and rounded. 20 gives 3.65, which rounds to 4. 30 gives 29.66, which rounds to 30. 100 gives 211.70, which rounds to 212. 50 gives 81.67, which rounds to 82. 10 is at or below the low edge 18.596 and gives 0. 200 is above the top and gives 255.
  - This matches the fixtures and the observed reply `{"min":18.596,"max":117.65,"count":4}` with corner `WW 99.054  WL 68.123  region`.
- **The Rec. 709 weights against the floor.** cornerstone 5.8.2's `tools/dist/esm/utilities/voi/windowlevel/getLuminanceFromRegion.js` uses the same `0.2126`, `0.7152` and `0.0722` on the colour branch. MIT source, read in `tools/oracle/node_modules`.
- **The ICC routing fixture.** For the gamma-1 to sRGB fixture, 5/255 encodes to about 0.1500, which is 38.25 of 255, and 64/255 encodes to about 0.5380, which is 137.2 of 255. So the floors 38 and 137 asserted in `an_applied_icc_profile_reaches_the_region_fold` are independent of the implementation.
- **`as` casts.** None in any added line of the ten touched Rust files or the three new test files, counted with grep. The f64 to f32 narrowing goes through the existing `f32_from_f64` helper.
- **Overflow.** The AC9 extent of 2^31 by 2^31 with an empty buffer gives `checked_mul(4)` and `checked_mul(12)` results of None on 64-bit, against `Some(0)`, so it refuses as Shape. The `colour_extent` count is bounded by the shared region cap.
- **`read_profile` against the main version.** It is equivalent for absent, Bytes, Empty and non-bytes values, with one lookup.
- **Each guard, mutated.** M1 to M4 below.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `cargo test -p ocelli-folder-viewer --test colour_region` | HEAD | now | 0, 9 passed |
| `cargo test -p ocelli-folder-viewer --lib read_profile` | HEAD | now | 0, 5 passed (AC3) |
| `cargo test -p ocelli-cache --test shape` | HEAD | now | 0, 10 passed (AC4) |
| `cargo test -p ocelli-pixel --lib palette` | HEAD | now | 0, 4 passed (AC6) |
| `cargo test -p ocelli-wasm --test committed_shape_independent`, and `--lib -- shape commit` | HEAD, host 64-bit | now | 0, 5 passed, and 0, 10 passed (AC9) |
| `node .../colour.mjs`, `node .../window.mjs` | release viewer rebuilt at 09:56 from HEAD, `packages/core` dist rebuilt | now | 0 and 0. AC2 passed as above. AC1 `linked region labels` shows the source `region` and the target `manual`. AC8 `undrawable region refusal`, choice 1, sentence `This image has no window to set.`, 0 region requests. Gesture ownership refused while pending, then committed |
| M1: `0.7152` changed to `0.7153` in `colour_extent` | measure.rs, reverted | now | 101, four colour_region rows FAILED |
| M2: `samples.len() != expected` changed to `>` | image.rs, reverted | now | 101, the 422, tilt, interleaved and planar rows FAILED |
| M3: `.checked_mul(12)` changed to `.checked_mul(20)` | session.rs, reverted | now | 101 in both suites. `independent_both_declared_sample_kinds_still_commit` and `committed_rgb_replicates...` got `Err(Shape)` |
| M4: `self.icc_depths = depths;` changed to `[8, 8, 8]` | color.rs, reverted | now | 101, `a_palette_declared_16_bit_profiles_by_its_declared_depth` FAILED |

## Defects

None.

## Smells

None.

## Nitpicks

### N1, a comment calls a checked multiply unchecked
`crates/ocelli-cache/src/image.rs:330` says "this multiply is the only unchecked step" directly above `checked_mul`. What is meant is "the only step `sample_count` does not check". Reword it.

### N2, run-together numbers in fixture comments
- `examples/folder-viewer/tests/colour_region.rs:371` reads "luminance50".
- `colour_region.rs:435` reads "neutral5 ->38.2513 and64 ->137.2066".
- `colour_region.rs:502` reads "declared16-bit ... as8 ... left8".
- `examples/folder-viewer/tests/browser/colour.mjs:295` reads "centre68.123/width99.054".

The values themselves are correct.

### N3, section citation one level short
`colour.mjs:295` cites "PS3.3 C.11.2.1.2 LINEAR". The LINEAR formula is C.11.2.1.2.1.

## Verified clean

- **Colour region route.** One pair is committed with `from: "region"`, and the link sends `from: "manual"`. The function is kept as LINEAR. Window and rescale noise do not enter the fold. An unapplied profile keeps device RGB. An applied profile reaches the fold. Both palette depth readings fold to the same RGB. Extremes accumulate across band boundaries.
- **`DecodedFrame::new` ordering.** Description first, then the container multiply, then length, then plane. The buffer is returned on every refusal, and the oracle's two sites carry the named stop reasons `volume-frame-refused` and `frame-shape-refused`. `tilt.rs`'s 24-byte buffer agrees with its description.
- **Committed tier.** The refusal comes after the ticket, length and viewport checks and before `remember_frame`. The bulk is dropped by `take()`. Replacement and retry are covered by the independent suite.
- **Palette depths.** They are computed once in `with_icc` and read per pixel. Nothing mutates `palette` after `with_icc`.
- **Documents.** The README region and linked-copy sentences (412, 483, 494 to 497) and use.html 798 agree with the code. That cornerstone applies no ICC profile is the plan's transcription and was not re-verified here. more.html has no F-279 row, which is what the plan specifies. The LLD entries exist in cache.md, pixel-pipeline.md and public-api.md.

## Limitations and handoff

- Not exercised:
  - AC5's oracle claim that no corpus frame trips the new refusal, which needs the GPU oracle and the corpus.
  - The wasm32 word-width half of AC4's overflow row. Only the 64-bit host ran.
  - `page-region.test.ts` under vitest.
  - The whole `viewer-browser` gate.
- This is a bounded clean review of the final tree. The backlog says `in-progress`, and closing the story remains with `/complete-feature`. The other participant's unstaged edits were left untouched.
