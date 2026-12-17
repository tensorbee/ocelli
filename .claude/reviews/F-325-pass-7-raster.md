# F-325 review, pass 7, raster area

**Reviewed**: staged tree `073b6040d4f9abc48fb7c0f638fefaf60703728b`
(`git write-tree` in `/data/projects/ocelli-wt/f325` at the start and at the
end of this pass), read as `git diff --cached 5b0ca350`. No unstaged tracked
change (`git diff --quiet` exit 0). Every probe and mutation ran in an rsync
copy at `/tmp/claude-1000/s/417646698672/scratchpad/p7-raster` with its
`.git` link removed and every `.rs` touched,
`CARGO_TARGET_DIR=/data/projects/ocelli/target/p3-raster`, `-j 2`. After the
last revert the copy's `cpu.rs` was byte-identical to the worktree's. The copy
and the probe files were then deleted.

**Author / reviewer**: author recorded as Atul Sharma. Reviewer is this
independent pass, an AI agent in the same harness. It authored none of the
diff, none of the remediation and none of passes 1 to 6.

**Result**: 1 defect, 1 smell, 2 nitpicks.

## Acceptance challenged

- **Pass 6 D1 closure, the `allocations()` rustdoc** (`cpu.rs:1086-1098`).
  Each sentence checked against `reserve_source` (`:1230-1242`),
  `reserve_rgb_source` (`:1256-1269`), `mono_geometry_for` (`:1850-1878`),
  `linear_geometry_for` (`:1893-1924`), both `fill`s, `take_display_memo`
  and `take_value_table`. `resize_storage` (`:1730-1757`) allocates nothing
  and counts nothing, so the summary line holds. A new probe sequence
  (aligned, rotated, aligned, rotated, aligned, settled 64 by 64) read
  1,1,1,1,1 nearest and 2,2,2,2,2 linear: a rotated rebuild after an aligned
  draw keeps capacity and the next aligned draw counts nothing, consistent
  with the rustdoc, whose rotated sentence is about the first build. Closed.
- **Pass 6 D2 closure, plan ownership table and Area C.** Rows at
  `F-325-design.md:543-545` now say the first nearest monochrome draw, the
  first axis-aligned linear draw, and the first linear monochrome draw that
  is not masked Stops, each citing D-41. Area C (`:744-747`) says the first
  nearest monochrome draw. All four match the code paths (`expand_mono`
  and `write_mono` are the only `take_value_table` callers, `write_mono_linear`
  returns through `write_mono_linear_colour_domain` before `take_display_memo`
  for masked Stops). Closed.
- **Pass 6 N1 closure.** Area C names `preset_key_identity`. Closed.
- **Pass 6 S1 closure, the same-texel arm's flags.** Both mutations red on the
  shipped suite (table). Closed.
- **New: the adjacency arms' flag guards.** Each of the six remaining flag
  conjuncts in the forward and mirrored arms was replaced by `true` in turn,
  against the shipped suite and against an independently derived sweep that
  compares the shipped draw with the in-tree `reference_mono_linear` (S1).

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `cargo test -p ocelli-render --lib --test cpu --test cpu_cache_identity -j 2` | copy of `073b6040`, unmodified | executed now | lib 175 passed 13 ignored, cpu 42, cpu_cache_identity 41, exit 0 |
| MUT-COL: drop `&& carry.column_neighbour == column.neighbour` at `cpu.rs:415`, `--lib linear_mono` | copy, reverted | executed now | red, `thin_and_one_axis`, label `fitted 3x magnification` |
| MUT-ROW: `cpu.rs:413` row flag compare to `true`, `--lib` | copy, reverted | executed now | red, 174 passed 1 failed, label `tall spacing` |
| `:421` forward arm `carry.row_neighbour == row.neighbour` to `true`, all three targets | copy, reverted | executed now | **green**, 175, 42, 41 |
| `:422` forward arm `carry.column_neighbour` to `true` | copy, reverted | executed now | **green**, 175, 42, 41 |
| `:423` forward arm `column.neighbour` to `true` | copy, reverted | executed now | red, lib 1 failed |
| `:438` mirrored arm `carry.row_neighbour == row.neighbour` to `true` | copy, reverted | executed now | **green**, 175, 42, 41 |
| `:439` mirrored arm `carry.column_neighbour` to `true` | copy, reverted | executed now | green, see note |
| `:440` mirrored arm `column.neighbour` to `true` | copy, reverted | executed now | green, see note |
| Probe `p7_sweep`: sources 2..=10 by 2..=10, CSS 1 to 12 by 1 to 24, four flip pairs, seven spacings, DPR 1, Grey 40/400, samples uniform in `[-160, 240)` | copy | executed now | 127,008 cases, unmutated 0 failures. `:421` red (first `3x2 css 2x3 flip h spacing (1,3)`), `:422` red (first `4x3 css 3x2`, no flip, spacing 1), `:438` red (first `3x2 css 2x3 spacing (1,3)`), `:439` and `:440` 0 failures |
| Probe `p7_pan`: 512 by 512 fitted into 512 CSS, `Zoom::new(0.7)`, pan `(0.85, 0.425)` | copy | executed now | unmutated identical. `:422` mutated differs from the reference |
| Probe `p7_zoompan`: 64 by 64 into 16 CSS, `Zoom::new(48.0)`, pan `(2.5, 2.5)` and 73 siblings | copy | executed now | unmutated 0 of 960 differ. `:438` mutated 74 differ. With `set_flip_horizontal(true)`, `:421` mutated 56 differ |
| `cpu-canvas.mjs` harness, wasm build, exhaustive `floor_fraction` | files unchanged since passes 2 and 3 | prior receipts | not re-run |

Note on `:439` and `:440`: the mirrored arm takes `carry.p00` and `carry.p01`,
which are always real reads of the carry's texel, so `carry.column_neighbour`
does not change the values. With `column.neighbour` false the right corner's
weight is zero, so a real value there moves at most the sign of a zero, which
`linear_rows`' rustdoc already states cannot move the preset address. Both
are defensive and their greenness is not a finding.

## Defects

### D1, `benchmarks.md` still describes the F322 profile as timing a retained copy

**Where**: `docs/lld/benchmarks.md:503-504`, against
`packages/core/browser/stack.mjs:399-428` and `crates/ocelli-wasm/src/canvas.rs:2986-3052`.

**What**: the doc says "Each F322 line reports milliseconds from entering the
monochrome publisher to the retained copy, time in the typed array copy and
time in putImageData." This diff removed the retained image and the copy
(`copy_presented`, `blit_retained` and `Publication::pixels` are gone), and
changed the profiler so that on the current glue the second number brackets
`new Uint8ClampedArray(...)` and `new ImageData(...)`. The profiler's own new
comment says "the same three numbers print: draw, the transient ImageData,
putImageData." On this tree there is no retained copy and no typed array copy
for the line to time.

**Why it is wrong**: a false sentence in an LLD the diff edits (microscope
section 3). It describes the present path D-40 changes.

**Evidence**: `grep -rn "typed array copy\|retained copy"` over `docs`, the
plan and `packages/core/browser` finds only these two lines.
`packages/wasm/dist/ocelli_wasm.js` (built 2026-12-17) holds the view and
`ImageData` markers the profiler's else branch requires.

**Scope and regression**: present on the current tree. The sentence predates
F-325 and F-325 made it false. A reader comparing a pre-change F322 line with
a post-change one would read the second column as the same quantity. Text
fix: name the three numbers as the profiler comment does, and say the
second was the typed array copy before F-325.

## Smells

### S1, three of the carry's adjacency-arm flag guards are pinned by no test

**Where**: `crates/ocelli-render/src/cpu.rs:421`, `:422` and `:438`, in
`LinearMono::pixel`.

**What**: the forward arm reuses `carry.p10` and `carry.p11` as this pixel's
left corners. Those are `0.0` placeholders when the carry pixel read no column
neighbour (`:422` guards it) or no row neighbour (`:421` guards the row half).
The mirrored arm reuses `carry.p01` as this pixel's lower-right corner, a
placeholder when the carry read no row neighbour (`:438`). Replacing any one
of the three with `true` leaves the whole shipped suite green while each is
reachable on an ordinary view:

- `:422`, a 512 by 512 frame fitted into a 512 CSS canvas at zoom 0.7 and
  panned (0.85, 0.425). The minification step exceeds one texel, so a pixel
  whose column fraction is zero, or whose column clamps at the left edge, is
  followed by one on the next column. Also the plain fit of a 4 by 3 source
  into a 3 by 2 canvas.
- `:438`, a 64 by 64 frame in a 16 CSS canvas at zoom 48, pan (2.5, 2.5).
  About one and a third texels span the row, so the carry from the last
  pixel of one target row meets the first pixel of the next row one column
  to its left, on the same source row with a different row fraction.
- `:421`, the same view flipped horizontally, which turns that crossing into
  the forward arm.

With each mutation the shipped bytes differ from `reference_mono_linear`.

**Why it is a smell**: the bytes are correct today. The failure mechanism is
the one pass 6 S1 named for the arm beside these: the guard is the only thing
that keeps a zero-weight placeholder out of a real blend, a refactor of the
match arms can drop it, and nothing goes red. Microscope section 4.

**Evidence**: the mutation and probe rows above. Each probe view is identical
to the reference without the mutation and differs with it.

**Scope and regression**: linear monochrome draw, unmasked or masked Grey.
This is the third pass in a row to find an unpinned carry guard (pass 4 S1
the mirrored adjacency, pass 6 S1 the same-texel flags), each remediation
pinning only the guard named. Smallest regression that ends the series: a
small-extent sweep through `pinned_case` or an equivalent non-panicking loop,
for example sources 2..=10 square-and-oblong, a few CSS extents, the four flip
pairs and a few spacings, with non-degenerate samples (the
`signed_ct_samples` air value displays as 0 under Grey 40/400, the same byte
as the placeholder, which hides placeholder leaks). The sweep above is
127,008 cases in 15.5 s in a debug test build. Adding the three named views as
`pinned_case` calls is the minimum, and each must be confirmed red under its
mutation.

## Nitpicks

### N1, "the carry never crosses a row" reads as target rows

`docs/lld/render-graph.md:719-723` calls it "A per-row corner carry ... so it
never crosses a row", the plan Area B says "the carry never crosses a row",
and the thin-extent test's rustdoc says "the carry must not cross rows" while
its inline comment two screens down says the carry runs "from the end of one
row to the start of the next". The carry is created once per draw (`:2248`)
and survives target row boundaries and outside pixels, which is exactly what
S1's `:421` and `:438` views and pass 6's row-flag case exercise. The prose is
true of source rows. Saying "never serves a corner from another source row"
would remove the ambiguity.

### N2, plan line citations

Area A to C still cite `cpu.rs:31-45`, `:711`, `:251-277`, `:1029-1040`,
`:1972-1990` and `:993-1006`, which no longer point at the named items. Area
H's "the view covers the same presented buffer the retained `ImageData`
covered" is loose too: the retained `ImageData` owned a JS buffer the
presented bytes were copied into. Neither changes behaviour.

## Verified clean

- **`allocations()` rustdoc**, every sentence, by code reading and the probe
  above. Source scratch and the display plane count their first reservation
  and are replaced by a larger one. Geometry, memo and table first builds are
  uncounted. A rotated first build leaves empty buffers. A key change within
  capacity counts nothing.
- **Field rustdoc** for `value_table`, `linear_geometry` and `display_memo`
  (`:1001-1029`). No code path sets any of the three back to `None`: every
  `take` is restored on both the success and the error path. The one `?`
  between `take_display_memo` and the restore (`PresetAddress::new`) cannot
  fail for `self.grey` or `self.stops`, which are preset kinds.
- **Plan ownership rows, Area C sentence and Deviations paragraph** against
  D-41 and the code.
- **D-41 row** against the code, including that a linear colour draw also
  builds the linear geometry (`raster_color_windowed` `:1420-1424`), which the
  row's "read by axis-aligned draws" covers.
- **D-40 row and `viewport.md`'s Present bullet** against `blit_presented`:
  a fresh view from `wasm_bindgen::memory()`'s `buffer` per call, an extent
  check against the device extent and the bound extent, nothing retained in
  `Publication`. "Five things" counts five bullets.
- **`render-graph.md`** cache description and **`feature-availability.md`**
  `CpuRaster` row against the cache shapes in the code.
- **Pass 6's three new pinned cases** go red under their mutations.

## Limitations and handoff

- No `bin/ocelli.sh gate`, oracle, corpus, clippy or wasm build. The present
  harness and the exhaustive floor test were not re-run, their files being
  unchanged since passes 2 and 3.
- All probes are native. The S1 views were not driven through the wasm
  session exports.
- Colour linear and masked Stops linear draws were read, not swept.
- `benchmarks.md` sits beside this area rather than in its named file list.
  It is reported here because it describes the present path.
- D1 is a text fix and S1 is test coverage. Both need a fresh pass. This is
  not sprint readiness.
