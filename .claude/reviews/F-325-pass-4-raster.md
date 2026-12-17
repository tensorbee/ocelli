# F-325 review, pass 4, raster area

**Reviewed**: staged tree `0660685bfebba133985ed79284487b2df0e6a971`
(`git write-tree` in `/data/projects/ocelli-wt/f325` at the start and at the
end of this pass), HEAD `2326a56a952e8fbe69e619e748dc8946cad90370` plus the
index, read as `git diff --cached 5b0ca350`. The worktree had no unstaged
tracked changes. Every probe and mutation ran in an rsync copy at
`/tmp/claude-1000/s/417646698672/scratchpad/p4-raster` with its `.git` link
removed, and `CARGO_TARGET_DIR=/data/projects/ocelli/target/p3-raster`, `-j 2`.
After the last revert the copy's `crates` sources matched the worktree (the
only differences were the ignored `crates/ocelli-wasm/pkg` build outputs,
which a concurrent run in the worktree was rewriting). The copy was then
deleted.

Changed in the area since pass 3 (tree `3f4a2dc9` to `0660685b`): `cpu.rs`
(one rustdoc line at `invalidate_table`), `docs/lld/render-graph.md` (carry
sentence), the plan (AC2 row, Area B carry paragraph, Deviations section),
`docs/hld/DEVIATIONS.md` (D-40 last clause removed, D-41 added) and
`docs/sprints/AS_BUILT.md` (Deviations line).

**Author / reviewer**: author recorded as Atul Sharma on `2326a56a`. Reviewer
is this independent pass, an AI agent in the same harness. It authored none of
the diff, none of the remediation and none of passes 1 to 3.

**Result**: 1 defect, 1 smell, 3 nitpicks.

## Acceptance challenged

- **D-41 against the code.** Each trigger and size the row names was traced
  to its allocation site and two of the triggers were executed with a probe
  that reads `CpuRaster::allocations()` and the private `value_table` and
  `display_memo` fields. Sizes are right. Steady-state reuse is right. The
  trigger list is not (D1).
- **D-40 after the correction.** The row now says the present path builds one
  transient `Uint8ClampedArray` view and one `ImageData` per presented frame,
  never allocates pixel storage and retains neither. That matches
  `blit_presented` (`crates/ocelli-wasm/src/canvas.rs:3005-3052`) and
  `Publication` (`:2524-2527`). The false clause pass 3 D1 named is gone.
- **Pass 3 nitpicks.** N1 (mirrored carry branch): closed in
  `docs/lld/render-graph.md:721-723` and plan Area B
  (`.claude/plans/F-325-design.md:697-700`). N2 (AC2 inventory): closed, AC2
  now names the four stage 1 and output range tests and the interacting window
  test, and the twelve tests do sit at `cpu_cache_identity.rs:237-606`. The
  rustdoc private link at `invalidate_table` (`cpu.rs:2037-2038`) is now plain
  code, and `RUSTDOCFLAGS="-D warnings" cargo doc -p ocelli-render --no-deps`
  exits 0. N3 (Compact `get` arm, cross-crate only) is unchanged and stays a
  carried note.
- **Linear carry, independently derived case.** A horizontally flipped,
  2x minified linear view (64 by 64 source into a 32 by 32 CSS canvas) was
  constructed and compared against `reference_mono_linear` through the
  shipped `pinned_case` helper. It is byte-identical on the tree. It is also
  the case that exposes S1.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `cargo test -p ocelli-render --lib --test cpu --test cpu_cache_identity -j 2` | copy of tree `0660685b` | executed now | lib 174 passed 13 ignored, cpu 42 passed, cpu_cache_identity 41 passed, exit 0 |
| `cargo clippy -p ocelli-render -p ocelli-viewport --all-targets -j 2` | copy | executed now | `Finished dev profile`, no warnings |
| `RUSTDOCFLAGS="-D warnings" cargo doc -p ocelli-render --no-deps -j 2` | copy | executed now | exit 0 |
| `python3 scripts/deviation_check.py` | worktree, read only | executed now | `OK: 41 deviations declared, every citation resolves` |
| Probe A: nearest and linear raster, first settled draw at rotation 0.4, then rotation 0 at the same 512 by 512 device | copy, test appended to `cpu_cache_identity.rs`, removed after | executed now | nearest `allocations()` 1, 1, 4; linear 2, 2, 4 |
| Probe B: linear raster, first draw `Interacting` at 256 by 256, then `Settled` at 512 by 512 on the same device | copy, removed after | executed now | `allocations()` 2, 2, 4 |
| Probe C: a linear-only monochrome raster draws once, then reads `value_table` and `display_memo` | copy, lib test, removed after | executed now | `table=false memo=true` |
| Probe D: flipped and unflipped linear at 2x and about 2.7x and 4x minification through `pinned_case` | copy, lib test, removed after | executed now | passes on the tree |
| Mutations, each on the full render suite above, reverted after | copy | executed now | table below |
| `cpu-canvas.mjs` present harness, F5 retained-ImageData mutation | `canvas.rs` and `cpu-canvas.mjs` unchanged since pass 3 | pass 3 receipt | harness exit 0, F5 red at `cpu-canvas.mjs:854` |
| `floor_fraction_agrees_on_every_f32_pattern --ignored` | `interpolation.rs` unchanged since pass 2 | pass 2 receipt | 215.42 s, exit 0 |

Mutation results:

| ID | Mutation | Result |
|----|----------|--------|
| P2D1 | `prepare_table` removed from `write_mono` | red, `an_interacting_window_change_is_not_served_from_the_table`, exit 101 |
| P2D2 | forward carry reads `p11` unconditionally (`self.corner(base + self.width + 1)?`) | red, `linear_mono_is_byte_identical_on_thin_and_one_axis_integer_extents`, exit 101 |
| P2S2 | `carry.row == row.index` dropped from the same-texel branch | red, same test, exit 101 |
| P2S1a | `slope: 0` | red, `a_rescale_slope_change_alone_is_not_served_from_the_table`, exit 101 |
| P2S1b | `intercept: 0` | red, `a_rescale_intercept_change_alone_is_not_served_from_the_table`, exit 101 |
| P2S3a | `ymin: 0` | red, `an_output_range_minimum_change_alone_is_not_served_from_the_table`, exit 101 |
| P2S3b | `ymax: 0` | red, `an_output_range_maximum_change_alone_is_not_served_from_the_table`, exit 101 |
| F1 | `LutIdentity` `identity: 0` | red, the freed-address and same-shape replacement tests, exit 101 |
| F2 | memo `entry.epoch == self.epoch` dropped | red, `the_linear_corner_memo_is_not_served_across_draws`, exit 101 |
| F4 | `GeometryKey::new` `dpr: 0` | red, `a_device_pixel_ratio_change_alone_is_not_served_from_the_geometry`, exit 101 |
| MIRRORROW | mirrored branch returns `carry.p00` for `p11` | red, `linear_mono_is_byte_identical_on_the_pinned_cases`, exit 101 |
| FWD2 | forward branch adjacency `checked_add(1)` to `checked_add(2)` | red, the thin-extent test and the random-view reference sweep, exit 101 |
| MIRROR | mirrored branch adjacency `column.index.checked_add(1)` to `checked_add(2)` (`cpu.rs:440`) | **green, exit 0** on the shipped suite. Red under probe D (`P4 zoom 0.5 flip true`) |

A first P2D2 variant written with `.unwrap_or(0.0)` was green, and is an
equivalent mutation rather than a gap: with `row.neighbour` false the row
weight is zero, so a finite `p11` contributes nothing. The `?` form above is
the one pass 2 named.

## Defects

### D1, D-41's trigger list does not match where the code reserves

**Where**: `docs/hld/DEVIATIONS.md:58`, against
`crates/ocelli-render/src/cpu.rs:652` and `:829` (`fill` returns before
sizing any buffer when the view is not axis-aligned), `:1323-1333` (the
nearest geometry is built only on a settled unmasked Nearest draw, the linear
one on any linear draw including an interacting one), `:2071` and `:2116`
(the only callers of `take_value_table` are the Nearest paths).

**What**: D-41 says the preset table is reserved "on the first monochrome
draw", the geometry "on the first draw of a geometry key, growing only when
the canvas grows", and that the cost is a possible growth "on the first
monochrome, first linear or first resized frame". Three reachable sequences
reserve elsewhere:

1. A raster whose first draw is rotated reserves no geometry buffer at all,
   because `fill` returns `Ok(0)` before `resize`. The first axis-aligned
   draw after it then allocates the buffers at an unchanged canvas. Probe A:
   nearest `allocations()` goes 1, 1, 4 and linear 2, 2, 4, on a 512 by 512
   device that never changed.
2. A raster whose first linear draw is an interaction sizes the linear
   footprints for the reduced extent `max(1, device / 2)`. The settle draw
   that follows grows them, again at an unchanged canvas. Probe B: 2, 2, 4.
3. A linear monochrome draw never reserves the preset table (probe C,
   `table=false memo=true`). The 768 KiB table is reserved on the first
   Nearest monochrome draw, so a folder-viewer session that selects Linear
   through `setCpuInterpolation` and later switches back reserves it
   mid-playback, on a frame that is neither the first monochrome frame nor a
   resize.

**Why it is wrong**: CLAUDE.md requires a departure from the HLD to be
recorded rather than improvised, and D-41 exists so a reader can enumerate
every point at which the CPU draw may grow `WebAssembly.Memory` against
section 17's "No allocation in the render loop. Pre-size everything at
viewport creation." (`docs/hld/17-cache-and-allocation.md:33`). A register
row that names the wrong trigger is a false sentence in that register. The
row's sizes (786,432 bytes, 65,536 and 49,152, checked against the compile
time asserts at `cpu.rs:91`, `:333`, `:339`), its HLD citations (checked
against `17-cache-and-allocation.md:33` and `23-performance-rules.md:20`)
and its steady-state claim are correct. Sequences 1 and 2 are counted by
`allocations()`, so they are visible to the counter, but not to a reader of
the deviation.

**Evidence**: probes A, B and C in the Evidence table, executed in the copy
and removed.

**Scope and regression**: present on the current tree. No pixel is wrong.
The smallest repair is in the row's text alone: say the table is reserved on
the first Nearest monochrome draw, the memo on the first linear monochrome
draw, and the geometry on the first axis-aligned draw and again whenever an
aligned draw needs more capacity than any earlier one held, which includes
the first full-extent draw after a reduced one. Deleting "growing only when
the canvas grows" and "first monochrome, first linear or first resized
frame" in favour of that sentence is enough. No test change is needed.

## Smells

### S1, the mirrored carry branch's adjacency guard has no test that fails without it

**Where**: `crates/ocelli-render/src/cpu.rs:436-452`, the guard
`column.index.checked_add(1) == Some(carry.column)` at `:440`. Coverage:
`random_view` (`cpu.rs:3627-3641`) never flips, and the only flipped linear
cases are the three in `linear_mono_is_byte_identical_on_the_pinned_cases`
(`:4284-4293`), all at the identity view's magnification.

**What**: the branch reuses the previous pixel's left corners as this
pixel's right ones. That is right only when the two pixels are one source
column apart. Changing the guard to two columns apart (MIRROR) leaves the
whole render suite green (exit 0). On a horizontally flipped linear view at
2x minification, the same mutation draws wrong bytes: probe D fails at
`P4 zoom 0.5 flip true`, the shipped frame disagreeing with
`reference_mono_linear` from the first row. The forward branch's identical
mutation (FWD2) is caught by the random sweep, because unflipped minified
views are swept. The mirrored one is not, because flipped minified views are
not.

**Why it matters**: the code is correct today, so this is not a defect. It is
the "would this test fail if the code were wrong" class: the guard is the only
thing between a flipped, zoomed-out linear CT and a quietly wrong pixel, and
an off-by-one there is the edit a later optimisation of the carry would make.
A flipped fitted 512 by 512 frame in a 256-pixel canvas is an ordinary
viewer state.

**Evidence**: MIRROR green on the full suite, red under probe D. FWD2 red on
the full suite.

**Scope and regression**: present on the current tree. The smallest
regression is one more `pinned_case` with `set_flip_horizontal(true)` on a
view minified by an exact integer factor of at least 2 (probe D's
`fitted(32, 32)` view of a 64 by 64 source is enough), or a flip in
`random_view`. Either goes red under MIRROR.

## Nitpicks

### N1, the plan's risk bullet and resolved-decision list still name only D-40

`.claude/plans/F-325-design.md:1322-1326` says "Render-loop allocation: none
in pixel storage" and names D-40 only, and the resolved list at `:1475-1477`
names D-40 only. The Deviations section (`:1383-1387`) and AS_BUILT now name
D-41. The bullet is not false, since the table and memo are not pixel
storage, but a reader of the risk register would not find the one-time
reservations there.

### N2, `CornerCarry`'s own rustdoc omits the mirrored case

`cpu.rs:251-262` describes the same-column and one-column-past reuse only.
The branch comment at `:444-446` and the two docs describe the mirror, so
this is incompleteness in one doc comment.

### N3, carried from pass 3 N3, the `MonoSource::get` Compact arm has no in-crate test

Not re-run this pass. The code is unchanged since pass 3, which showed it red
cross-crate in `ocelli-wasm`.

## Verified clean

- **D-40** now true against `blit_presented` and `Publication`. The view is
  built from `wasm_bindgen::memory()`'s current `buffer` per call and nothing
  on the Rust side allocates between reading the frame address and the
  `putImageData` (`Reflect::get` and two JS constructors only).
- **D-41 sizes, citations and steady state.** `take_value_table` and
  `take_display_memo` allocate only when the slot is `None`, and every success
  and error path that takes them puts them back (`cpu.rs:2071-2095`,
  `:2116-2140`, `:2213-2255`). The two `?` between take and put-back in
  `write_mono_linear` (`PresetAddress::new` on a palette, `usize::try_from`
  of a `u32`) cannot fire for the raster's own preset tables on 32 or 64 bit
  targets, so the memo is not dropped in practice. Geometry `rebuild` reuses
  capacity and counts any growth. The "30 fps with no skipped frame" claim is
  backed by `docs/lld/benchmarks.md:724` and plan AC24.
- **Table identity** still complete: every mutated field went red (P2S1a,
  P2S1b, P2S3a, P2S3b, F1), `shaded_cached` and `resolve_entry` read only
  the chain, the colormap's preset and `linear_byte_ramp(chain)`, and the
  mask never enters the table.
- **Memo and carry.** F2, P2D2, P2S2, MIRRORROW and FWD2 all red.
- **Geometry key.** F4 red. `View::cache_key` covers the fourteen fields.
- **Docs.** `viewport.md` has five bullets under "Five things",
  `feature-availability.md` and `render-graph.md` match the code apart from
  the carry wording now fixed. AC2 names its tests.
- **Casts and `unsafe`.** No new non-test cast or `unsafe` since pass 3.

## Limitations and handoff

- No `bin/ocelli.sh gate`, oracle or corpus run. `cpu-canvas.mjs` and the
  wasm build were not re-run because `canvas.rs` and the harness are
  unchanged since pass 3's receipt. The exhaustive `floor_fraction` test was
  not re-run (pass 2 receipt, file unchanged).
- Probes B and C were native. The wasm session paths that reach them
  (`draw_interaction`, `setCpuInterpolation`) were read, not executed.
- Session, decode and documentation areas outside the listed paths were not
  reviewed.
- D1 is a text fix to `DEVIATIONS.md:58`. S1 needs one test. Both need a
  fresh pass over the changed material. This is not sprint readiness.
