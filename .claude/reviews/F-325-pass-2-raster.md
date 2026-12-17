# F-325 review, pass 2, raster area

**Reviewed**: staged tree `ddf0fc78b58dcd25ed121c21b513e9ef377bab2e`
(`git write-tree` at the start of this pass), which is HEAD
`2326a56a952e8fbe69e619e748dc8946cad90370` plus the staged edits, read as
`git diff --cached 5b0ca350`. Area paths:
`crates/ocelli-render/src/cpu.rs`, `crates/ocelli-render/src/interpolation.rs`,
`crates/ocelli-render/src/colour.rs`,
`crates/ocelli-render/tests/cpu_cache_identity.rs`,
`crates/ocelli-render/tests/cpu.rs`,
`crates/ocelli-viewport/src/presentation.rs`,
`crates/ocelli-viewport/src/view.rs`, `crates/ocelli-wasm/src/canvas.rs`,
`packages/core/cpu-canvas.mjs`, `docs/lld/render-graph.md`,
`docs/lld/viewport.md`, `docs/lld/feature-availability.md` and
`docs/hld/DEVIATIONS.md` D-40.

The index moved after the pin. The current `git write-tree` is
`66259701427e47d23ac424bfdb017a85fc089586`, and
`git diff-tree --no-commit-id --name-only -r ddf0fc78 662597 -- <area paths>`
prints nothing, so every area blob is identical at both trees. The later
index changes are the concurrent remediation's paths and are separate
material.

**Author / reviewer**: author recorded as Atul Sharma for `2326a56a` and
`5b0ca350`. Reviewer is this independent pass. Independence limitation: the
reviewer is an AI agent in the same harness, the worktree is shared with
concurrent remediation jobs, and nothing here attributes those jobs to the
author of this diff. Pass 1 was a different independent pass and its two
defects were remediated before this one.

**Result**: 2 defects, 3 smells, 2 nitpicks.

## Acceptance challenged

- **AC1** (`.claude/plans/F-325-design.md:568`). The settled nearest draw
  equals a fresh draw. `the_same_state_twice_writes_the_same_bytes`
  (`crates/ocelli-render/tests/cpu_cache_identity.rs:221`) goes red when
  `prepare_table` stops bumping the generation (M70, exit 101) and when
  `shaded_cached` serves an entry from another generation (M71, exit 101).
  Rejected wrong behaviour: a table entry served across a presentation
  change.
- **AC2** (`:569`). The twelve `*_is_not_served_from_the_table` tests
  (`:237-645`) are red under the matching mutations: M21 `inverts: false`,
  M22b `colormap: Grey`, M23 the LUT buffer address in place of the
  descriptor identity, M25 `center: 0`, M26 `width: 0`, M27
  `function: Linear`. The universal sentence in the trigger, "Every input
  that changes the table's answer is not served from it", is broader than
  the twelve named inputs. The stage-1 rescale `slope` and `intercept`
  (`crates/ocelli-viewport/src/presentation.rs:327-331`) and the window
  `ymin` and `ymax` (`:344-351`) are table inputs in `TableIdentity`, and
  dropping the slope, `ymin` or `ymax` leaves the whole shipped suite green
  (M28d, M29c, M30b, exit 0 each). The intercept is the same shape and was
  not separately mutated. A reviewer probe that changes only the slope
  (`probe_modality_slope_change`) is red under M28c (exit 101), so the
  field is load-bearing and the suite does not discriminate it. See S1 and
  S3.
- **AC3** (`:570`). The seventeen isolated
  `*_change_alone_is_not_served_from_the_geometry` tests (`:793-1029`) are
  each red under the mutation of their one field. Spot checks: M1 `dpr: 0`
  red at `:786`, M2 `device: [0, 0]` red at `:786`, M3 `target: [0, 0]`
  red at `:787`, all exit 101. M18 `fitted: 0` stays green (exit 0), which
  AC3 says is expected because `View::fit` is `fitted`'s only setter.
  Pass 1 D1 is closed.
- **AC4** (`:571`). `floor_fraction_agrees_on_every_f32_pattern` passes in
  release in 215.42 s (exit 0) and is red under M40b, the tie changed from
  `half - 1` to `half` (exit 101, 203.28 s). M41, the significand even test
  set to true, and M44, `shift > 23` changed to `>= 23`, are red on the
  edge and coarse-grid tests. M42 and M43 are green because the removed
  branches are mathematically redundant.
- **AC18** (`:585`). Read, not executed. `packages/core/cpu-canvas.mjs`
  needs a `wasm-pack` build and Chromium. The counters are self-consistent:
  the bind retains zero `ImageData` and zero `Uint8ClampedArray`
  (`:890`), each writing publish adds one of each (`:891`), a resize adds
  none (`:899`) and the publish after it adds one of each (`:900-901`),
  and the colour bind is zero (`:918`). The probe at `:297-299` proves the
  counter sees a `Uint8ClampedArray` construction.
- **D-40** (`docs/hld/DEVIATIONS.md:57`). WHATWG defines
  `new ImageData(data, sw, sh)` as setting `this.data` to the actual
  `ImageDataArray` with no copy, so the wrapper is a JavaScript object and
  not pixel storage. `blit_presented` (`crates/ocelli-wasm/src/canvas.rs:3007`)
  rebuilds the view from `memory.buffer` on every call, so a memory growth
  cannot leave a detached view. This is a specification check, not a
  runtime observation.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `cargo test -p ocelli-render --test cpu_cache_identity -j 3` | clean copy, tree `ddf0fc78`, probes removed | executed now | 36 passed, exit 0 |
| `cargo test -p ocelli-render --lib -j 3` | clean copy | executed now | 173 passed, 13 ignored, exit 0 |
| `cargo test -p ocelli-render --test cpu -j 3` | clean copy | executed now | 42 passed, exit 0 |
| `cargo test -p ocelli-wasm --lib the_cold_u16_commit_draws_every_f32_commit_byte -j 3` | clean copy | executed now | 1 passed, 151 filtered out, exit 0 |
| `cargo test -p ocelli-render --lib --release floor_fraction_agrees_on_every_f32_pattern -- --ignored` | clean copy | executed now | 1 passed in 215.42 s, exit 0 |
| `cargo clippy -p ocelli-render -p ocelli-viewport -p ocelli-wasm --all-targets -j 3` | clean copy | executed now | `Finished dev profile`, exit 0, no warnings |
| `python3 scripts/prose_check.py` | worktree | executed now | `OK: voice rules clean over 2508 file(s)`, exit 0 |
| `python3 scripts/prose_check.py --staged` | index | executed now | `OK: voice rules clean over 22 file(s)`, exit 0 |
| Mutations M1 to M80 | clean copy, reverted after each | executed now | table below |
| Reviewer probes | clean copy, green clean and red under the named mutation | executed now | table below |

Mutation results, all re-run on the clean copy and reverted:

- Red on the shipped suite: M1 `dpr: 0`, M2 `device: [0, 0]`, M3
  `target: [0, 0]`, M4 `source: [0, 0]`, M5 `radians: 0`, M6
  `flip_horizontal: 0`, M7 `flip_vertical: 0`, M8 `zoom: 0`, M9 `pan_x: 0`,
  M10 `pan_y: 0`, M11 `column_mm: 0`, M12 `row_mm: 0`, M13 `shift_col: 0`,
  M14 `shift_row: 0`, M15 `anchor_x: 0`, M16 `anchor_y: 0`, M17
  `fit_scale: 0`, M19 nearest geometry always reused, M20 linear geometry
  always reused, M21 `inverts: false`, M22b `colormap: Grey`, M23 LUT
  address instead of identity, M25 `center: 0`, M26 `width: 0`, M27
  `function: Linear`, M31 `prepare_table` removed from `expand_mono` (9
  tests), M40b `floor_fraction` tie, M41 significand even test, M44
  `shift > 23` to `>= 23`, M50 epoch not advanced, M51 memo texel key
  narrowed, M52b carry direction swapped, M52c2 mirror branch wrong, M53
  complement `one + fraction`, M54 blend sum order, M60 stored preset
  entry byte plus one, M62 contiguous offset plus one, M64 ramp direction
  swapped, M67b contiguous clause dropped, M68b contiguous multiple
  dropped, M69b repeat fill wrong, M70 no generation bump, M71 serve any
  generation, M72 and M72b cached hit byte plus one, M80 row-reuse
  condition dropped.
- Green on the shipped suite and red only under a reviewer probe: M28c
  slope dropped from `ModalityIdentity` (`probe_modality_slope_change`,
  red at `cpu_cache_identity.rs:278`), M32c `prepare_table` removed from
  `write_mono` (`probe_interaction_window_change`, red at `:313`), M52d
  carry row guard dropped (`probe_one_column_carry_row_guard`, red at
  `cpu.rs:4851`), M52e `p11` row guard dropped (`probe_thin_only`, red at
  `cpu.rs:4143`).
- Green on the shipped suite with no probe: M18 `fitted: 0` (expected by
  AC3), M20 `invalidate_table` as a no-op (expected, the test doc admits
  it), M28d slope dropped, M29c `ymin: 0`, M30b `ymax: 0`, M32d
  `prepare_table` removed from `write_mono`, M42 and M43 redundant
  branches, M61b `MonoSource::Compact` word plus one in the render crate.
- Cross-crate: M61c `MonoSource::Compact` word plus one is red in
  `cargo test -p ocelli-wasm --lib the_cold_u16_commit_draws_every_f32_commit_byte`
  (exit 101, `session.rs:10154`).

Probe commands:

- `probe_modality_slope_change` draws with slope 1.0 then slope 2.0 on one
  raster and compares the second draw with a fresh raster. Green clean,
  red under `slope: 0` in `ModalityIdentity::Rescale` (exit 101).
- `probe_interaction_window_change` draws at `RasterQuality::Interacting`
  with window centre 2048 then 1024 and compares the second draw with a
  fresh raster. Green clean, red under `prepare_table` removed from
  `write_mono` (exit 101).
- `probe_one_column_carry_row_guard` draws a 2 by 8 source into a 1 by 8
  device, Linear, and compares shipped against the reference path. Green
  clean, red under `carry.row == row.index` dropped (exit 101).
- `probe_thin_only` pins an 8 by 4 source into an 8 by 4 device with
  spacing 0.9 mm by 1.0 mm, Linear, so the rows are integer and the
  columns fractional, and compares shipped against the reference path.
  Green clean, red under the `p11` row guard dropped (exit 101).

## Defects

### D1, `write_mono`'s `prepare_table` call is load-bearing and no test discriminates it

**Where**: `crates/ocelli-render/src/cpu.rs:2115`, reached from
`crates/ocelli-render/src/cpu.rs:1323-1346` and
`crates/ocelli-wasm/src/session.rs:2311` (`draw_interaction`).

**What**: `write_mono` calls `self.prepare_table(presentation)` before
`take_value_table`. It is the second of the two call sites, the first being
`expand_mono` at `:2070`. Removing the `write_mono` call leaves the whole
shipped suite green: `cargo test -p ocelli-render --lib --test cpu --test
cpu_cache_identity` reports 173, 42 and 36 passed, exit 0 (M32d). A
reviewer probe that draws at `RasterQuality::Interacting` with window
centre 2048 and then 1024 on one raster is green clean and red under the
removal (exit 101). The shipped table tests use `RasterQuality::Settled`
(`cpu_cache_identity.rs:165-190`), so they reach `expand_mono` and never
`write_mono` with a changed presentation.

**Why it is wrong**: microscope rule 4, a guard that does not go red when
the thing it protects is removed was never a guard. The table is a memo
keyed by generation (`cpu.rs:1971-1989`). Without the call, the generation
stays at the previous presentation's value, and `shaded_cached` serves
entries the previous window resolved. The interaction path is reachable:
the session draws the reduced grid through `draw_interaction`, and a window
change during a pan or a window drag updates the presentation the next
interaction draw reads.

**Evidence**: M32d green (exit 0) and `probe_interaction_window_change`
red under M32c (exit 101, `cpu_cache_identity.rs:313`).

**Scope and regression**: the code is correct today. The defect is
coverage on a reachable path. The smallest meaningful regression is one
test that draws twice at `Interacting` with a changed window and compares
the second frame with a fresh raster, or a masked settled draw with a
changed window. A future edit that drops the call would ship a stale window
during interaction with a green suite.

### D2, the `p11` row guard in `LinearMono::pixel` is load-bearing and no pinned case reaches it

**Where**: `crates/ocelli-render/src/cpu.rs:428-432`, inside the forward
carry branch of `LinearMono::pixel`.

**What**: the forward branch reads `p11` only when `row.neighbour` is true
and uses `0.0` otherwise. Removing that guard and reading
`self.corner(base + self.width + 1)` unconditionally leaves the shipped
suite green (M52e, exit 0), including
`linear_mono_is_byte_identical_on_the_pinned_cases`. A reviewer probe that
pins an 8 by 4 source into an 8 by 4 device with spacing 0.9 mm by 1.0 mm,
Linear, so the rows are integer and the columns fractional, is green clean
and red under the removal (exit 101). The removed guard reads a texel one
row past the last row and the draw returns `RasterError::Length` where the
shipped draw writes bytes.

**Why it is wrong**: microscope rule 4. The anisotropic spacing, integer
rows and fractional columns combination is reachable through the session:
a CT with non-square pixel spacing at a zoom that makes the rows integer
and the columns fractional draws through `write_mono_linear`. The pinned
cases include "non-square spacing" (`cpu.rs:4247-4250`) with spacing 0.7 by
1.9, which makes both axes fractional, and "flip" and "zoom", but none with
one axis integer and the other fractional on the last row.

**Evidence**: M52e green on the shipped suite (exit 0) and
`probe_thin_only` red under M52e (exit 101, `cpu.rs:4143`).

**Scope and regression**: the code is correct today. The smallest
meaningful regression is the pinned case above, added to
`linear_mono_is_byte_identical_on_the_pinned_cases`. A future edit that
drops the guard would turn a valid anisotropic draw into a `Length`
refusal with a green suite.

## Smells

### S1, the stage-1 rescale `slope` and `intercept` are in `TableIdentity` and no shipped test discriminates them

`ModalityIdentity::Rescale` carries `slope.to_bits()` and
`intercept.to_bits()` (`crates/ocelli-viewport/src/presentation.rs:327-331`).
Dropping the slope leaves the shipped suite green (M28d, exit 0). The
intercept is the same shape and was not separately mutated, so its coverage
is inferred from the slope's. A reviewer probe that changes only the slope
is red under the drop (exit 101), so the field is load-bearing. The session
cannot change the slope on an existing `Presentation` (`Presentation` has
only `set_window`, `set_invert` and `set_colormap`), so the gap is on the
`ocelli-render` public API rather than the session. The maintenance hazard
is a future edit that drops a field and ships a stale table to a caller
that passes a different `Presentation`. The smallest fix is a test that
draws twice with slope 1.0 and 2.0 and compares with a fresh raster.

### S2, the carry row guard is load-bearing only for a one-column linear draw and no shipped fixture has one

`carry.row == row.index` (`crates/ocelli-render/src/cpu.rs:411`) keeps the
four-corner carry from crossing rows. Dropping it leaves the shipped suite
green (M52d, exit 0). A reviewer probe that draws a 2 by 8 source into a 1
by 8 device, Linear, is red under the drop (exit 101). A one-column target
is reachable as the reduced interaction grid of a two-pixel-wide canvas,
because `reduced_extent` is `max(1, device / 2)` (`session.rs:2682`). The
maintenance hazard is a stale corner served across rows on that path. The
smallest fix is the one-column pinned case.

### S3, the window `ymin` and `ymax` are in `VoiIdentity::Window` and no shipped test discriminates them

`VoiIdentity::Window` carries `ymin.to_bits()` and `ymax.to_bits()`
(`crates/ocelli-viewport/src/presentation.rs:344-351`). Dropping either
leaves the shipped suite green (M29c and M30b, exit 0 each). The session
and the `Presentation` window setters fix the range at
`WINDOW_DISPLAY_RANGE` (0.0, 255.0) (`presentation.rs:18`, `:240-241`,
`:277-278`), so the gap is on the `ocelli-render` public API, where a
caller can construct a `Presentation` with another range. The maintenance
hazard is a future caller that varies the range and is served the previous
range's entries. The smallest fix is a test that changes only the output
range and compares with a fresh raster, or a comment that the fields are
defensive.

## Nitpicks

### N1, the plan and the LLD do not name the corner carry

`.claude/plans/F-325-design.md:686-727` (Area B) describes the per-axis
footprints and the `display_memo` corner memo, and the bit-identity
argument covers the memo and the complement. It does not name
`CornerCarry` (`cpu.rs:251-277`), which is a separate per-pixel reuse with
its own four-field key. `docs/lld/render-graph.md:712-720` and
`docs/lld/feature-availability.md:35` likewise mention the corner memo and
not the carry. The code's own doc comment argues the carry's bit identity
correctly (`cpu.rs:251-261`). A reader of the plan would not know the carry
exists. Add one sentence to Area B and the render-graph paragraph.

### N2, `MonoSource::Compact` is not exercised by any `ocelli-render` test

The render crate's tests pass `MonoSource::Stored` (`raster_into`) and never
`MonoSource::Compact`. M61b, the compact word plus one, is green across the
whole render crate (exit 0).
The compact arm is covered cross-crate by
`the_cold_u16_commit_draws_every_f32_commit_byte`, which is red under M61c
(exit 101, `session.rs:10154`). A note for the render crate's own suite
rather than a defect, because the session test is the caller that uses the
compact form.

## Verified clean

- **Table identity.** `TableIdentity` (`presentation.rs:132`) covers the
  colormap, `chain.inverts()`, the modality rescale and LUT descriptor
  identity, the VOI window, function and LUT descriptor identity, and the
  output range. M21, M22b, M23, M25, M26 and M27 each turn a table test
  red, including the freed-address replacement (M23, the buffer address in
  place of the descriptor identity). M70 and M71 turn
  `the_same_state_twice_writes_the_same_bytes` red, so the generation bump
  and the generation check are both load-bearing.
- **Preset table.** `preset_key` (`cpu.rs:2991`) is exact over every `i16`
  and `u16`. M60, the stored preset entry byte plus one, turns four lib
  tests red, including `every_sixteen_bit_integer_matches_the_full_chain`.
  M62, the contiguous offset plus one, turns three tests red. M64, the ramp
  direction swapped, turns four colour tests red. The key range is
  compile-time checked against the table length (`cpu.rs:38-52`).
- **`floor_fraction`.** The exhaustive test passes in release (215.42 s,
  exit 0) and is red under M40b (exit 101). M41 and M44 are red on the edge
  and coarse-grid tests. M42 and M43 are green because the removed branches
  are mathematically redundant, which is a comment-level fact and not a
  coverage hole.
- **Linear memo and blend.** M50 (epoch not advanced), M51 (memo texel key
  narrowed to `u32`), M52b (carry direction swapped), M52c2 (mirror branch
  wrong), M53 (complement `one + fraction`) and M54 (blend sum order) are
  each red on the pinned cases or the memo tests. The mirror branch is
  reachable and covered by the flip pinned cases.
- **Nearest geometry.** M19 (nearest geometry always reused) turns
  `expanded_mono_matches_full_sampling_across_source_and_display_changes`
  and `fit_anisotropic_spacing_shift_flip_quarter_turn_and_zoom` red.
  M20 (linear geometry always reused) turns the three
  `the_linear_geometry_rebuilds_*` lib tests red. M80 (row-reuse condition
  dropped) turns seven `tests/cpu.rs` tests red, including the anisotropic
  fixture.
- **Contiguous tile and repeat fill.** M67b (contiguous clause dropped)
  turns four tests red. M68b (contiguous multiple dropped) turns one test
  red. M69b (repeat fill wrong) turns five tests red.
- **Pass 1 D1.** The seventeen isolated geometry tests are each red under
  the mutation of their one field (M1 to M17), and M18 `fitted: 0` stays
  green as AC3 says. Pass 1 D1 is closed.
- **Pass 1 D2.** The test is renamed to
  `a_draw_after_invalidate_table_matches_a_fresh_draw`
  (`cpu_cache_identity.rs:646`) and its comment says it exercises the
  explicit call rather than proving it is the only thing that saves the
  frame. M20 (the hook as a no-op) stays green, which the test doc admits.
  Pass 1 D2 is closed.
- **Pass 1 N1.** AC3 now says "Interpolation is not a key field" and names
  `set_interpolation`'s selection between the two geometries and
  `an_interpolation_change_is_not_served_from_the_table`
  (`.claude/plans/F-325-design.md:570`). Pass 1 N1 is closed.
- **Pass 1 N2.** The anisotropic fixture now asserts the second target
  row's bytes (`tests/cpu.rs:978-982`), and M80 turns it red. Pass 1 N2 is
  closed.
- **Present path.** `blit_presented` (`canvas.rs:3007`) rebuilds the
  `Uint8ClampedArray` over `wasm_bindgen::memory().buffer` on every call,
  refuses an extent or length mismatch, issues one `putImageData`, and
  drops both objects. `Publication` retains only the context and the
  extent. `sync_cpu_buffer` (`session.rs:2630`) allocates a fresh zeroed
  buffer on a length change, and `record_presentation` swaps a full frame
  or zeroes and replicates a reduced one, so no stale presented bytes
  survive a resize or a reduced frame. `resize_cpu` calls
  `sync_cpu_buffer` (`session.rs:2424-2435`), so the `resize_cpu_canvas`
  doc claim that the session resizes its own presented buffer is accurate.
- **Docs.** `docs/lld/viewport.md:656-714` has exactly five bullets
  (Clear, Present, Readback, Refit, Colour invert) under "Five things here
  are its". `docs/lld/feature-availability.md:35` names the 98,304-entry
  table, `TableIdentity`, `GeometryKey`, the corner memo and the compact
  handle, and its measured numbers match AC24. `docs/hld/DEVIATIONS.md:57`
  is D-40. `docs/lld/render-graph.md:712-720` matches the code's key and
  invalidation rules.
- **Casts and `unsafe`.** The only new non-test casts are
  `PRESET_KEY_OFFSET as i32` (justified at the site, 32,768 fits an `i32`)
  and `u16::MAX as usize` (widening), both in compile-time asserts
  (`cpu.rs:48-52`). The test-file casts are bounded by the test constants
  or are pointer-to-integer. No `unsafe` is added in the area diff.
- **Prose check** is clean over the worktree (2508 files) and over the
  staged set (22 files).
- **Clippy** is clean over `ocelli-render`, `ocelli-viewport` and
  `ocelli-wasm` with `--all-targets`.

## Limitations and handoff

- `packages/core/cpu-canvas.mjs` was read, not run. It needs a `wasm-pack`
  build and Chromium. AC18's canvas observation, including the
  memory-growth detach case, remains unexercised in this pass.
- No `bin/ocelli.sh gate` run, as instructed. No oracle run and no corpus
  run.
- The mutation sweep covers the area's key fields, the table, the preset
  range, the interpolation kernel, the linear memo and carry, the
  contiguous tile, the repeat fill, the row reuse and the present path. It
  does not enumerate every fixture in `tests/cpu.rs`, and it does not
  re-run every `ocelli-wasm` session test.
- D1 and D2 are coverage defects on reachable paths, and S1, S2 and S3 are
  coverage smells. The code is correct in every case. Remediation is a
  small number of discriminating tests, then a fresh independent pass over
  the new tree. This is not sprint readiness.
- The concurrent session, decode and documentation remediations are
  separate material and were not reviewed here.

## REPORT

**Result**: 2 defects, 3 smells, 2 nitpicks. Pass 1 D1 and D2 are closed,
and pass 1 N1 and N2 are closed.

**Files changed**: only
`.claude/reviews/F-325-pass-2-raster.md` was created. No tracked or staged
file in the worktree was edited. The throwaway copy at
`/tmp/opencode/f325p2-raster` and its target directory were deleted after
the probes were reverted.

**Proving commands**:

```bash
# clean baselines, clean copy
cargo test -p ocelli-render --test cpu_cache_identity -j 3
cargo test -p ocelli-render --lib -j 3
cargo test -p ocelli-render --test cpu -j 3
cargo test -p ocelli-wasm --lib the_cold_u16_commit_draws_every_f32_commit_byte -j 3
cargo test -p ocelli-render --lib --release floor_fraction_agrees_on_every_f32_pattern -- --ignored
cargo clippy -p ocelli-render -p ocelli-viewport -p ocelli-wasm --all-targets -j 3
python3 scripts/prose_check.py
python3 scripts/prose_check.py --staged

# the green shipped-suite mutations behind D1, D2, S1, S2, S3
# M32d: remove prepare_table from write_mono, then
cargo test -p ocelli-render --lib --test cpu --test cpu_cache_identity -j 3
# M52e: read p11 unconditionally in the forward carry, then
cargo test -p ocelli-render --lib linear_mono_is_byte_identical_on_the_pinned_cases -j 3
# M52d: drop carry.row == row.index, then
cargo test -p ocelli-render --lib --test cpu --test cpu_cache_identity -j 3
# M28d: slope 0 in ModalityIdentity::Rescale, then the same suite
# M29c: ymin 0, M30b: ymax 0, then the same suite

# the reviewer probes, green clean and red under the matching mutation
probe_interaction_window_change      # red under M32c, exit 101
probe_thin_only                      # red under M52e, exit 101
probe_one_column_carry_row_guard     # red under M52d, exit 101
probe_modality_slope_change          # red under M28c, exit 101
```
