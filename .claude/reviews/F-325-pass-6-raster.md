# F-325 review, pass 6, raster area

**Reviewed**: staged tree `3e34a276e972eebf1cd878db8c28cfc2d3691371`
(`git write-tree` in `/data/projects/ocelli-wt/f325` at the start and at the
end of this pass), read as `git diff --cached 5b0ca350`. No unstaged tracked
change. Every probe and mutation ran in an rsync copy at
`/tmp/claude-1000/s/417646698672/scratchpad/p6-raster` with its `.git` link
removed, `CARGO_TARGET_DIR=/data/projects/ocelli/target/p3-raster`, `-j 2`.
After the last revert `diff -r --exclude target` of the copy's `crates`
against the worktree printed nothing. The copy was then deleted.

**Author / reviewer**: author recorded as Atul Sharma. Reviewer is this
independent pass, an AI agent in the same harness. It authored none of the
diff, none of the remediation and none of passes 1 to 5.

**Result**: 2 defects, 1 smell, 2 nitpicks.

## Acceptance challenged

- **Pass 5 D1 closure, D-41 against the code.** Seventeen states across six
  sequences were probed through `allocations()` and the private
  `value_table`, `display_memo`, `mono_geometry` and `linear_geometry`
  fields. Every one matches the D-41 row as now worded. Closed. The plan's
  ownership table still carries the old triggers (D2).
- **Pass 5 D2 closure.** The thin-extent test's `///` block is attached to
  `linear_mono_is_byte_identical_on_thin_and_one_axis_integer_extents`
  again, and the flipped test sits above it with only an inline comment.
  Closed. A scan of every `#[test]` in `crates/ocelli-render/src/cpu.rs`,
  `tests/cpu.rs`, `tests/cpu_cache_identity.rs`, `tests/cpu_linear_timing.rs`,
  `tests/cpu_preset_timing.rs`, `interpolation.rs` and `colour.rs`, base
  against staged, found no test that had a doc comment at `5b0ca350` and lost
  it, and every documented F-325 test's first doc line names that test's own
  subject.
- **Pass 5 N1 closure.** The preset table is now in the `allocations()` list.
  The same list makes a false claim about source scratch (D1).
- **New: the carry's same-texel branch.** Its two neighbour-flag guards were
  mutated one at a time against views derived from the footprint rule, a
  fitted odd magnification and an anisotropic thin view (S1).

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `cargo test -p ocelli-render --lib --test cpu --test cpu_cache_identity -j 2` | copy of tree `3e34a276`, unmodified | executed now | lib 175 passed 13 ignored, cpu 42 passed, cpu_cache_identity 41 passed, exit 0 |
| Probe `p6_probe` in `linear_identity`, removed after | copy | executed now | table below |
| MUT-YMIN: `ymin: ymin.to_bits()` to `ymin: 0` in `presentation.rs:349`, `--test cpu_cache_identity` | copy, reverted | executed now | red, `an_output_range_minimum_change_alone_is_not_served_from_the_table`, 1 failed |
| MUT-COL: drop `&& carry.column_neighbour == column.neighbour` at `cpu.rs:415`, `--lib --test cpu --test cpu_cache_identity` | copy, reverted | executed now | green, 175, 42 and 41 passed |
| MUT-COL plus probe: 16 by 16 signed CT fitted into a 48 by 48 CSS canvas, DPR 1, linear Grey, through `pinned_case` | copy | executed now | red, shipped differs from `reference_mono_linear` at `cpu.rs:4150`. Same probe without the mutation is green |
| MUT-ROW: drop `&& carry.row_neighbour == row.neighbour` at `cpu.rs:413`, `--lib` | copy, reverted | executed now | green, 176 passed (175 plus the 3x probe) |
| MUT-ROW plus probe: 2 by 8 source, `set_spacing` (1, 6) and (6, 1), fitted into a 1 by 24 CSS canvas | copy | executed now | red at `cpu.rs:4150`. Same probe without the mutation is green |
| Doc attachment scan, awk over `git show 5b0ca350:` and `git show :` | worktree, read only | executed now | no doc comment lost or misattached |
| `cargo test -- --list` | copy | executed now | the three Area C tests are `cpu::preset_key_identity::*` |
| `cpu-canvas.mjs` harness, wasm build, `floor_fraction` exhaustive | `canvas.rs`, `cpu-canvas.mjs`, `interpolation.rs` unchanged since pass 3 | passes 2 and 3 receipts | not re-run |

Probe output, 64 by 64 source and canvas at DPR 1 unless named. `mono` and
`lin` are the geometry's column capacity, `None` when not built.

| State | alloc | table | memo | mono | lin |
|-------|-------|-------|------|------|-----|
| nearest, `open` only | 0 | no | no | None | None |
| nearest, after `reserve_source(64, 64)` | 1 | no | no | None | None |
| nearest, `Interacting` 32 by 32 | 1 | yes | no | None | None |
| then `Settled` | 1 | yes | no | 64 | None |
| linear, after `reserve_source` | 2 | no | no | None | None |
| three settled linear draws | 2 | no | yes | None | 64 |
| then nearest settled | 2 | yes | yes | 64 | 64 |
| then linear again | 2 | yes | yes | 64 | 64 |
| nearest, masked Stops settled | 1 | yes | no | None | None |
| then unmasked rotated 0.4 | 1 | yes | no | 0 | None |
| then unmasked aligned | 4 | yes | no | 64 | None |
| linear, masked Stops rotated settled | 2 | no | no | None | 0 |
| then masked Grey rotated `Interacting` 16 by 16 | 2 | no | yes | None | 0 |
| then unmasked aligned `Interacting` 16 by 16 | 4 | no | yes | None | 16 |
| then settled 64 by 64 | 6 | no | yes | None | 64 |
| then resized to 32 and drawn | 6 | no | yes | None | 64 |
| then resized back to 64 and drawn | 6 | no | yes | None | 64 |

## Defects

### D1, the `allocations()` rustdoc says source scratch's first build is not counted

**Where**: `crates/ocelli-render/src/cpu.rs:1088-1096`, against
`reserve_rgb_source` (`:1256-1268`) and `reserve_source` (`:1230-1241`).

**What**: the rustdoc says "The first builds are not counted, because they
are a raster's initial reservation rather than a growth: source scratch is
reserved outside a draw, the cached monochrome geometry allocates its buffers
once, ...", then "Each is kept for the raster's lifetime." Source scratch's
first build is counted: `reserve_rgb_source` increments `allocations` whenever
`rgb_scratch.len() < pixels`, which includes the first call, and
`reserve_source` increments it again for the first display plane under
Linear. Neither scratch is kept for the raster's lifetime either: a larger
reservation replaces the `Vec` (`self.rgb_scratch = scratch`,
`self.display_scratch = vec![0.0; pixels]`).

**Why it is wrong**: a false claim in public rustdoc (microscope severity
table). This is the counter every "a draw does not allocate" assertion reads,
and the session tests read it as `cpu_allocations()`
(`crates/ocelli-wasm/src/session.rs:4122-4161`). A reader taking the rustdoc
at its word expects `allocations()` to read 0 after `reserve_source` and will
misread a test that captures `reserved = allocations()` after it, as
`a_colour_only_raster_never_allocates_the_preset_table` does
(`cpu.rs:5184-5186`).

**Evidence**: probe rows 1, 2 and 5: `open` 0, `reserve_source` 1 for
nearest and 2 for linear, with no draw in between.

**Scope and regression**: present on the current tree, introduced by
F-325 (the base said only "A draw does not increment it."). No pixel and no
count changes. Text fix: say source scratch is reserved outside a draw and
its reservations are counted, and list only the four draw caches as
uncounted first builds. Pass 5 N1's second half, that a rotated first draw
builds an empty geometry and the aligned draw after it is counted as three
growths (probe, masked Stops nearest rows), is still true of "allocates its
buffers once" and can go in the same edit.

### D2, the plan's ownership table still names the old reservation triggers

**Where**: `.claude/plans/F-325-design.md:543-545`, and Area C at `:744-747`.

**What**: the ownership table says the preset table is acquired by
"`CpuRaster::open` or the first mono draw", the linear geometry and
footprints by "The first linear draw", and the corner memo by "The first
linear monochrome draw". Area C says "The table is `None` until the first
monochrome draw". Against the code:

1. `CpuRaster::open` never reserves the table (probe row 1, and
   `a_colour_only_raster_never_allocates_the_preset_table` asserts
   `value_table.is_none()` after `open`).
2. A linear monochrome draw never reserves the table (probe, three settled
   linear draws, table=no). Only the nearest monochrome route reads it
   (`expand_mono` `:2073`, `write_mono` `:2118`).
3. A first linear draw on a rotated view builds an empty geometry with no
   footprints (probe, `lin` 0). The footprints are reserved by the first
   axis-aligned linear draw.
4. A first linear monochrome draw that is masked Stops reserves no memo
   (probe, memo=no). It returns through `write_mono_linear_colour_domain`
   (`:2189-2201`) before `take_display_memo`.

**Why it is wrong**: false claims in the plan, and they contradict the
approved D-41 row, which says the same four things correctly. Pass 5 D1
corrected D-41 and "the plan's matching sentence" in the Deviations section
(`:1386-1391`), and this table and the Area C sentence carry the wording it
replaced. A reader enumerating where `WebAssembly.Memory` may grow from the
plan gets an `open`-time reservation that does not exist and misses the
masked Stops and rotated cases.

**Evidence**: probe table above, rows 1, 6, 12 and 13.

**Scope and regression**: present on the current tree, plan text only. Point
the three rows and the Area C sentence at D-41's triggers, or replace the
cells with "see D-41".

## Smells

### S1, the carry's same-texel neighbour guards are pinned by no test

**Where**: `crates/ocelli-render/src/cpu.rs:411-415`, the first
`Some(carry)` arm of `LinearMono::pixel`.

**What**: the arm reuses all four carried corners only when
`carry.row_neighbour == row.neighbour` and
`carry.column_neighbour == column.neighbour`. A carry built by a pixel whose
fraction was zero holds `0.0` for the neighbour corner, so serving it to a
fractional pixel with the same index blends a zero corner with a non-zero
weight. Removing either guard leaves the whole shipped suite green
(MUT-COL, MUT-ROW), while both cases are reachable:

- Column guard. A fitted 3x magnification puts consecutive target columns on
  one source index with fractions 0 and 1/3. A 16 by 16 frame fitted into a
  48 by 48 canvas, or a 256 by 256 MR fitted into 768, does this. With the
  guard removed the shipped bytes differ from `reference_mono_linear`.
- Row guard. The carry survives from a row's last pixel to the next row's
  first, so a one-column target with 3x vertical magnification reaches it. A
  2 by 8 source with anisotropic spacing fitted into a 1 by 24 canvas does
  this. With the guard removed the bytes differ.

**Why it is a smell**: the bytes are correct today, so this is not a defect.
The failure mechanism is concrete: the guard is the only thing that keeps a
zero-weight placeholder out of a real blend, a refactor that reorders or
simplifies the match arms can drop it, and no test goes red. This is pass 4
S1's class for the arm beside it, and `render-graph.md:723` and the plan
(`:701-703`) both state the flags as part of the key. Microscope section 4.

**Evidence**: the four MUT rows in the evidence table. Each probe passes
with the guard present and fails with it removed.

**Scope and regression**: linear monochrome draw, every unmasked or masked
Grey frame. Smallest regression: add the two views above as `pinned_case`
calls, beside `linear_mono_is_byte_identical_on_a_flipped_minified_view`,
and confirm each goes red under its mutation.

## Nitpicks

### N1, Area C names the wrong test module

`.claude/plans/F-325-design.md:761-765` says
`every_sixteen_bit_integer_matches_the_full_chain`,
`nearest_draw_on_sixteen_bit_data_matches_the_full_chain` and
`the_key_range_covers_signed_and_unsigned_sixteen_bit` are in "the
`linear_identity` module added by `9e126351`". They are in
`preset_key_identity` (`cpu.rs:4835`), here, on `exp/f322-final-a` and at
`9e126351` itself. `cargo test linear_identity` selects none of them. The
test names are exact, so they stay findable.

### N2, the plan's raster line citations drifted

Area A to C cite `cpu.rs:31-45` for `PRESET_ENTRIES` (now `:48-91`),
`cpu.rs:711` for `LinearGeometry` (now `:725`), `cpu.rs:251-277` for
`CornerCarry` (now `:264`) and `cpu.rs:1029-1040` for the memo
(`take_display_memo` is now `:1953`). None matches `exp/f322-final-a`
either. Same class as session passes 2 and 3 N1 and N2.

## Verified clean

- **D-41 against the code**, every trigger and every cost example: the table
  by the nearest monochrome route only, including an interaction and a
  masked frame, never by linear or colour. The memo by linear monochrome
  except masked Stops, including an interaction and a rotated draw. The
  nearest geometry only when settled, unmasked and aligned. The linear
  geometry's footprints by any aligned linear draw. The first nearest frame
  after linear playback, the first aligned after rotated, the first unmasked
  after masked and the first settled after an interaction all reserve or
  grow where D-41 says. A shrink then regrow of the canvas reuses capacity.
- **D-41 sizes.** 98,304 entries of 8 bytes is 786,432, compile-time
  asserted at `cpu.rs:91`. 4,096 memo entries of 16 bytes native and 12 on
  wasm32 are 65,536 and 49,152, asserted at `:331-341`.
- **The plan's Deviations paragraph** (`:1382-1394`) and resolved decision
  (`:1484-1487`) match D-41.
- **`allocations()` rustdoc lists the preset table.** Pass 5 N1's first half
  is closed.
- **Doc attachment.** No test lost its doc comment against the base. The
  thin-extent block is back on its own test.
- **`TableIdentity`.** MUT-YMIN goes red on the matching single-field test.
- **Carry adjacency arms.** Read against the corner layout: the forward arm
  takes `carry.p10` and `carry.p11` as this pixel's left corners only when
  the carry had a column neighbour, and the mirrored arm takes `carry.p00`
  and `carry.p01` as this pixel's right corners only when this pixel has one.
  Pass 5's MIRROR mutation receipt stands.
- **Present path.** `blit_presented` (`canvas.rs:3005-3052`) builds the view
  from `wasm_bindgen::memory()`'s `buffer` per call, checks the frame length
  against the device extent and the bound extent, and `Publication` holds no
  image. `viewport.md`'s "Five things" counts five bullets, and the Present
  bullet matches the code and D-40.
- **`feature-availability.md` and `render-graph.md`** rows for `CpuRaster`
  match the cache shapes in the code.

## Limitations and handoff

- No `bin/ocelli.sh gate`, oracle, corpus, clippy or wasm build run. The
  present harness and the exhaustive floor test were not re-run, because
  their files are unchanged since passes 2 and 3.
- The probes are native. The session triggers that reach these sequences
  were read in pass 5 and not executed through the wasm exports here.
- Colour nearest draws were read, not probed.
- D1 and D2 are text fixes and S1 is two test cases. All three need a fresh
  pass. This is not sprint readiness.
