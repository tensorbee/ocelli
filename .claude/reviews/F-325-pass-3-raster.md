# F-325 review, pass 3, raster area

**Reviewed**: staged tree `3f4a2dc99178c79f6b544fe1cbc03bb1a44101b0`
(`git write-tree` in `/data/projects/ocelli-wt/f325` at the start of this
pass), HEAD `2326a56a952e8fbe69e619e748dc8946cad90370` plus the index, read as
`git diff --cached 5b0ca350`. The worktree had no unstaged changes
(`git diff --stat` printed nothing). Every probe and mutation ran in an rsync
copy at `/tmp/claude-1000/s/417646698672/scratchpad/p3-raster` with its
`.git` link removed, so no git command in the copy could touch the shared
index. The copy was diffed back against the worktree after the last revert
and was identical.

Area paths: `crates/ocelli-render/src/cpu.rs`, `interpolation.rs`,
`colour.rs`, `crates/ocelli-render/tests/cpu.rs`, `tests/cpu_cache_identity.rs`,
`crates/ocelli-viewport/src/presentation.rs`, `view.rs`,
`crates/ocelli-wasm/src/canvas.rs`, `packages/core/cpu-canvas.mjs`,
`docs/lld/render-graph.md`, `docs/lld/viewport.md`,
`docs/lld/feature-availability.md`, `docs/hld/DEVIATIONS.md` D-40, and
`.claude/plans/F-325-design.md` Areas A, B, C and their ACs.

Changed since pass 2 (tree `ddf0fc78` to `3f4a2dc9`, area paths only):
`cpu.rs` (+50, the thin and one-axis-integer pinned test),
`cpu_cache_identity.rs` (+148, slope, intercept, ymin, ymax and interacting
window tests), `docs/lld/render-graph.md` (corner carry sentence) and the plan
(Area B carry paragraph, line references).

**Author / reviewer**: author recorded as Atul Sharma on `2326a56a` and
`5b0ca350`. Reviewer is this independent pass, an AI agent in the same
harness. It authored none of the diff, none of the remediation and neither
earlier pass.

**Result**: 1 defect, 0 smells, 3 nitpicks.

## Acceptance challenged

- **AC1 and AC2, table identity.** Every field of `TableIdentity` was dropped
  in turn and each turned a shipped test red: slope, intercept, ymin, ymax
  (new tests, see Evidence) and the descriptor identity (`identity: 0`, red in
  the freed-address and same-shape replacement tests). Rejected wrong
  behaviour: a value table served across a stage 1 or stage 2 change, and a
  LUT named by anything weaker than its never-reused identity.
- **AC2, interaction path.** Removing `prepare_table` from `write_mono` is
  now red in `an_interacting_window_change_is_not_served_from_the_table`
  (`cpu_cache_identity.rs:1172`).
- **AC3, geometry key.** Dropping `dpr` from `GeometryKey::new` is red in
  `a_device_pixel_ratio_change_alone_is_not_served_from_the_geometry`
  (`:786`). The other sixteen fields were mutated in pass 2 and the code is
  unchanged since.
- **AC4, `floor_fraction`.** The odd-significand tie mutation (`half - 1` to
  `half`) is red in two cheap non-ignored tests, so the gate does not depend
  on the exhaustive ignored run to catch it. The exhaustive run was not
  repeated, because `interpolation.rs` is byte-identical to the tree pass 2
  ran it on.
- **AC18, present path.** Executed for the first time in this review loop.
  `node packages/core/cpu-canvas.mjs` against a fresh `wasm-pack --dev` build
  exits 0. A mutation that keeps one `ImageData` per extent across frames,
  the plausible "optimisation" D-40 exists to forbid, is red at
  `cpu-canvas.mjs:854` with a white pixel where black was expected. That is a
  quietly stale presented frame, and the suite catches it.
- **Independently derived discriminating case.** The corner carry was checked
  by hand against `blend_points`' corner rule. Each carried value is a pure
  function of the texel index and the two neighbour flags, all four of which
  are in the entry, and the carry is disabled on a rotated view because
  `LinearGeometry::fill` leaves `fractional_columns` false when not aligned
  (`cpu.rs:828-831`). The mirror branch's extra `carry.column_neighbour`
  requirement is conservative and not load-bearing.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `cargo test -p ocelli-render --lib --test cpu --test cpu_cache_identity -j 2` | copy of tree `3f4a2dc9` | executed now | lib 174 passed 13 ignored, cpu 42 passed, cpu_cache_identity 41 passed, exit 0 |
| `cargo clippy -p ocelli-render -p ocelli-viewport --all-targets -j 2` | copy | executed now | `Finished dev profile`, no warnings |
| `wasm-pack build crates/ocelli-wasm --dev --target web --out-dir target/boundary-wasm` then `node packages/core/cpu-canvas.mjs` | copy, Playwright from the worktree's `tools/oracle/node_modules` | executed now | build exit 0, harness exit 0 |
| Mutations, each on the full render suite above, reverted after | copy | executed now | table below |
| Held `ImageData` per extent in `blit_presented`, then the wasm build and `cpu-canvas.mjs` | copy | executed now | exit 1, `cpu-canvas.mjs:854`, actual `[255,255,255,255]`, expected `[0,0,0,255]` |
| `MonoSource::get` Compact arm `+ 1.0`, `cargo test -p ocelli-wasm --lib cold_u16` | copy | executed now | exit 101, `the_cold_u16_commit_draws_every_f32_commit_byte` at `session.rs:10157` |
| `floor_fraction_agrees_on_every_f32_pattern --ignored` | tree `ddf0fc78`, `interpolation.rs` unchanged since | pass 2 receipt | 215.42 s, exit 0 |

Mutation results:

| ID | Mutation | Result |
|----|----------|--------|
| P2D1 | `prepare_table` removed from `write_mono` | red, `an_interacting_window_change_is_not_served_from_the_table` (`cpu_cache_identity.rs:1172`), exit 101 |
| P2D2 | forward carry reads `p11` unconditionally | red, `linear_mono_is_byte_identical_on_thin_and_one_axis_integer_extents` (`cpu.rs:4129`), exit 101 |
| P2S2 | `carry.row == row.index` dropped from the same-texel branch | red, same test (`cpu.rs:4148`, the one-column case), exit 101 |
| P2S1a | `slope: 0` in `ModalityIdentity::Rescale` | red, `a_rescale_slope_change_alone_is_not_served_from_the_table`, exit 101 |
| P2S1b | `intercept: 0` | red, `a_rescale_intercept_change_alone_is_not_served_from_the_table`, exit 101 |
| P2S3a | `ymin: 0` in `VoiIdentity::Window` | red, `an_output_range_minimum_change_alone_is_not_served_from_the_table`, exit 101 |
| P2S3b | `ymax: 0` | red, `an_output_range_maximum_change_alone_is_not_served_from_the_table`, exit 101 |
| P2N2a | compact repeat-one key `+ PRESET_KEY_OFFSET + 1` | red, `compact_draw_on_every_u16_matches_the_stored_draw` (`cpu.rs:5123`), exit 101 |
| P2N2b | `MonoSource::get` Compact arm `f32::from(word) + 1.0` | green in the render crate (exit 0), red cross-crate in `ocelli-wasm` (exit 101) |
| F1 | `LutIdentity` `identity: 0` | red, the freed-address test (`:636`) and the same-shape replacement test (`:390`), exit 101 |
| F2 | memo `entry.epoch == self.epoch` dropped | red, `the_linear_corner_memo_is_not_served_across_draws` (`cpu.rs:4457`), exit 101 |
| F3 | `floor_index` odd-significand `half - 1` to `half` | red, `floor_fraction_agrees_on_the_edges` and `floor_fraction_keeps_the_coarse_grid_answers`, exit 101 |
| F4 | `GeometryKey::new` `dpr: 0` | red, `a_device_pixel_ratio_change_alone_is_not_served_from_the_geometry`, exit 101 |
| F5 | `blit_presented` keeps one `ImageData` per extent | red, `cpu-canvas.mjs:854`, exit 1 |

## Defects

### D1, the draw now allocates on the heap and no deviation records it, while D-40 says the draw allocates nothing

**Where**: `docs/hld/DEVIATIONS.md:57` (D-40, "and the draw allocates
nothing"), against `crates/ocelli-render/src/cpu.rs:2021-2035`
(`take_value_table`), `:1951-1968` (`take_display_memo`), `:1866-1873`
(first `MonoGeometry::build` inside `mono_geometry_for`) and the matching
first `LinearGeometry::build` at `:1910-1919`, all reached from
`raster_mono_into`.

**What**: the base drew with a per-draw 16 KiB stack array
(`git show 5b0ca350:crates/ocelli-render/src/cpu.rs`, line 893) and no heap
allocation in a draw. F-325 allocates inside the draw call: the 786,432-byte
preset table on the first monochrome draw, the 65,536-byte (49,152 on wasm32)
corner memo on the first linear monochrome draw, the geometry `Vec`s on the
first build, and a growth on any later key change that needs more capacity.
`CpuRaster::allocations` deliberately does not count the first three
(`cpu.rs:1085-1095`, and the comments at `:1866-1870` and `:2010-2016` say
so, to keep "the existing 'a draw does not allocate' assertions" unchanged).
So the per-draw `assert_eq!(raster.allocations(), before)` in
`crates/ocelli-render/tests/cpu.rs:148-168` is still green on a draw that
allocates 768 KiB. The shipped test
`a_colour_only_raster_never_allocates_the_preset_table` demonstrates it:
`value_table` is `None` before `raster_into` (`cpu.rs:5180`), `Some` after it
(`:5200`), and `allocations()` is unchanged (`:5201`).

**Why it is wrong**: `docs/hld/17-cache-and-allocation.md:33` is normative:
"No allocation in the render loop. Pre-size everything at viewport creation.
A frame that allocates is a frame that can stutter." Section 26 repeats the
first sentence (`docs/hld/23-performance-rules.md:20`). The plan's Area C
chose lazy allocation (`.claude/plans/F-325-design.md:741-744`), but its
Deviations section lists only D-40 (`:1378-1382`), and D-40 covers the
transient `ImageData` only. CLAUDE.md requires a departure from the HLD to be
raised in `DEVIATIONS.md`, and D-21 is the precedent for recording an
allocation rather than claiming none. D-40's closing clause "and the draw
allocates nothing" is then a false sentence in a normative register, and
the allocation counter that would expose it is blind to it by design. That
is the microscope's "a counter incremented only by one buffer owner cannot
establish zero allocations".

**Evidence**: the three test lines above, read and executed green in the
baseline run (lib 174 passed). The base stack array at line 893 of the
`5b0ca350` file.

**Scope and regression**: present on the current tree. Concrete failure
scenario: the first monochrome frame after `bindCpuCanvas` in the render
worker reserves 768 KiB of wasm linear memory inside `publishCpuCanvas`, and
the first frame after a switch to Linear reserves the memo there too. Each
can grow `WebAssembly.Memory` mid-frame, the stutter section 17 names, and a
caller reading D-40 is told it cannot happen. No pixel is wrong, which is why
this is a claims and deviation defect rather than an arithmetic one. The
smallest repair is either to reserve the table, the memo and the first
geometry outside the draw (at `open` or `reserve_source`, which
`a_colour_only_raster_never_allocates_the_preset_table` would then need
restated) or to add a deviation row for the lazy first-use reservation and
delete "and the draw allocates nothing" from D-40. Which one is a design
decision for the plan owner. This finding was not raised by passes 1 or 2.

## Smells

None.

## Nitpicks

### N1, the carry descriptions omit the mirrored branch

`docs/lld/render-graph.md:720-723` says the carry hands corners on "when it
reads the same texel or the next column", and the plan's Area B paragraph
(`.claude/plans/F-325-design.md:696-701`) says the same. `LinearMono::pixel`
has a third branch, the previous column on a flipped view
(`cpu.rs:435-452`), which reuses the two left corners as the right ones. The
sentences are incomplete rather than false, and the code comment describes
the branch. Pass 2 N1 (name the carry at all) is closed.

### N2, AC2's inventory does not name the five new table tests

AC2 (`.claude/plans/F-325-design.md:569`) still lists twelve inputs and "the
twelve `*_is_not_served_from_the_table` tests in `cpu_cache_identity.rs:237-645`".
The remediation added five more beyond `:1029` (slope, intercept, ymin, ymax,
interacting window) that are the AC's real evidence for those inputs. The
sentence is not false, but a reader auditing AC2 against the trigger
"every input that changes the table's answer" would not find them.

### N3, carried from pass 2 N2, the `MonoSource::get` Compact arm has no in-crate test

The new `compact_draw_on_every_u16_matches_the_stored_draw` closes the
repeat-one expanded arm (P2N2a red). It draws through the identity view,
which never calls `MonoSource::get`, so the `get` arm used by `write_mono`,
the linear corner read and the run path is still green in the render crate
under P2N2b. It is red cross-crate in `ocelli-wasm`, so this stays a note.

## Verified clean

- **Pass 1 D1, D2, N1, N2** closed in pass 2, and the code they cover is
  unchanged since. F4 re-confirms one geometry field.
- **Pass 2 D1, D2, S1, S2, S3** closed. Each new test goes red under the
  exact mutation pass 2 named (P2D1, P2D2, P2S2, P2S1a, P2S1b, P2S3a,
  P2S3b), including the intercept, which pass 2 had only inferred. Pass 2 N1
  closed (see N1 for the remaining gap). Pass 2 N2 partly closed (N3).
- **`TableIdentity` completeness.** Traced against `LutChain::apply`:
  stage 1 is the LUT or rescale, stage 2 the LUT or window with its output
  range, stage 3 is `Identity` or `Inverse` reflected about `voi.output_range`
  (`lut.rs:613-620`), which for a LUT is derived from `bits_per_entry`
  (`lut.rs:477-481`). The colormap selects the preset. `PresetAddress` and
  `linear_byte_ramp` read only the chain. No `&mut self` method on
  `LutDescriptor` exists, and a clone takes a fresh identity, so a key can
  only rebuild too often.
- **`View::cache_key`** covers all fourteen `View` fields
  (`view.rs:83-98`). `css_of` takes no CSS size, so the CSS box reaches the
  geometry only through the view and the device extent, both in the key.
- **`preset_key`** checked by hand: the bias `2^23 + 32768` keys exactly the
  integers in `[-32768, 65536)`, refuses `-0.0`, fractions, NaN and both
  infinities, and the inlined copy in `expand_mono_rows` and the compact
  `word + 32768` index agree with it.
- **Ramp table** in `colour.rs`: `f32_from_u32(step)` equals the old
  `floor(coord * 1024)` for every step below 1024, so `RampBytes` holds the
  same byte the per-pixel expression rounded.
- **Memo and carry lifetime.** The memo is served only at the draw's epoch
  (F2 red), the carry is `None` at the start of every draw, and both are per
  raster.
- **Present path.** `blit_presented` (`canvas.rs:3007-3052`) refuses a length
  or extent disagreement, rebuilds the view from `memory.buffer` each call,
  and retains nothing. `Publication` holds only the context and the extent.
  The harness passes and F5 shows a retained image is caught.
- **Docs.** `docs/lld/viewport.md` has five bullets under "Five things",
  `docs/lld/render-graph.md` and `docs/lld/feature-availability.md` match the
  key and table code apart from N1, and D-40's ImageData sentences match the
  code. Its last clause is D1.
- **Casts and `unsafe`.** No new non-test cast or `unsafe` since pass 2.

## Limitations and handoff

- No `bin/ocelli.sh gate`, oracle or corpus run. The exhaustive
  `floor_fraction` test was not repeated (pass 2 receipt, file unchanged).
- `cpu-canvas.mjs` ran on this Linux host under Playwright's Chromium. No
  memory-growth case was constructed by hand. F5 shows the harness catches a
  retained image without one.
- The session, decode and documentation areas outside the listed paths were
  not reviewed. `ocelli-wasm` was run only for the `cold_u16` filter.
- D1 needs a plan-owner decision (pre-size or record), then a fresh pass over
  the changed material. This is not sprint readiness.
