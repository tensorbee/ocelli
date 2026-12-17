# F-325 review, pass 5, raster area

**Reviewed**: staged tree `03091e53a5cba67945ac88660ffe756f18697612`
(`git write-tree` in `/data/projects/ocelli-wt/f325` at the start and at the
end of this pass), read as `git diff --cached 5b0ca350`. The worktree had no
unstaged tracked changes. Every probe and mutation ran in an rsync copy at
`/tmp/claude-1000/s/417646698672/scratchpad/p5-raster` with its `.git` link
removed, and `CARGO_TARGET_DIR=/data/projects/ocelli/target/p3-raster`, `-j 2`.
After the last revert the copy's `crates` matched the worktree (`diff -r`
reported only the ignored `crates/ocelli-wasm/target`). The copy was then
deleted.

Changed in the area since pass 4 (tree `0660685b` to `03091e53`): `cpu.rs`
(CornerCarry rustdoc, new test
`linear_mono_is_byte_identical_on_a_flipped_minified_view`), `DEVIATIONS.md`
D-41, the plan's risk bullet, Deviations section and resolved decisions, and
`AS_BUILT.md`.

**Author / reviewer**: author recorded as Atul Sharma. Reviewer is this
independent pass, an AI agent in the same harness. It authored none of the
diff, none of the remediation and none of passes 1 to 4.

**Result**: 2 defects, 0 smells, 1 nitpick.

## Acceptance challenged

- **Pass 4 D1 closure, D-41 against the code.** Pass 4's three sequences were
  replayed with a probe reading `allocations()` and the private
  `value_table`, `display_memo`, `mono_geometry` and `linear_geometry`
  fields. All three now match the row. Three further sequences, derived from
  the draw entry conditions at `cpu.rs:1318-1333` and `:2189-2201`, do not
  (D1).
- **Pass 4 S1 closure.** The mirrored adjacency mutation goes red on the new
  test. Closed.
- **Pass 4 N1 and N2.** The plan's risk bullet and resolved decisions name
  D-41, and CornerCarry's rustdoc names the mirrored row. Closed, though the
  test insertion moved a neighbouring doc comment (D2).

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `cargo test -p ocelli-render --lib --test cpu --test cpu_cache_identity -j 2` | copy of tree `03091e53`, unmodified | executed now | lib 175 passed 13 ignored, cpu 42 passed, cpu_cache_identity 41 passed, exit 0 |
| MIRROR: `column.index.checked_add(1) == Some(carry.column)` to `checked_add(2)` at `cpu.rs:441`, `cargo test --lib flipped_minified` | copy, reverted after | executed now | red, `linear_mono_is_byte_identical_on_a_flipped_minified_view` panics at `cpu.rs:4150` `flipped 2x minified`, 1 failed |
| Probe `p5_sequences`, lib test in `linear_identity`, removed after | copy | executed now | table below |
| `python3 scripts/deviation_check.py` | worktree, read only | executed now | `OK: 41 deviations declared, every citation resolves` |
| `cpu-canvas.mjs` harness, wasm build, `floor_fraction` exhaustive | `canvas.rs`, `cpu-canvas.mjs`, `interpolation.rs` unchanged since pass 3 | passes 2 and 3 receipts | not re-run |

Probe output, 64 by 64 source, 64 by 64 CSS canvas at DPR 1, `alloc` is
`allocations()` (1 for nearest and 2 for linear after `reserve_source`
alone), `cap` is the geometry's column capacity:

| Sequence | After first draw | After second draw |
|----------|------------------|-------------------|
| A, nearest, `Interacting` aligned full extent, then `Settled` | table=true, mono_geo=none | mono_geo=cap64 |
| B, nearest, masked `Settled` aligned, then `set_mask(None)` and `Settled` | table=true, mono_geo=none | mono_geo=cap64 |
| C, linear, masked Stops `Settled`, then masked Grey `Settled` | memo=false, lin_geo=cap64 | memo=true |
| D, linear, 6 settled draws alternating flip | alloc=2 memo=true cap64 | unchanged |
| E nearest, rotated 0.4 then aligned (pass 4 A) | alloc=1 cap0 | alloc=4 cap64 |
| E linear, rotated 0.4 then aligned (pass 4 A) | alloc=2 cap0 | alloc=4 cap64 |
| F nearest, `Interacting` 32 by 32 then `Settled` (pass 4 B) | mono_geo=none | alloc=1 cap64 |
| F linear, `Interacting` 32 by 32 then `Settled` (pass 4 B) | alloc=2 cap32 | alloc=4 cap64 |

E, F linear and pass 4's probe C (linear never reserves the table, visible in
C and D here as table=false) now match D-41.

## Defects

### D1, D-41 still names the wrong trigger for the nearest geometry and the memo

**Where**: `docs/hld/DEVIATIONS.md:58`, against
`crates/ocelli-render/src/cpu.rs:1318-1333` (`settled_nearest` requires
`RasterQuality::Settled`, `Interpolation::Nearest` and `self.mask.is_none()`,
and only then calls `mono_geometry_for`), `cpu.rs:1383-1386` (colour nearest
uses `index_map_aligned`, no cached geometry), and `cpu.rs:2189-2201`
(a masked Stops linear draw returns through
`write_mono_linear_colour_domain` before `take_display_memo`). Also
`.claude/plans/F-325-design.md:1388`.

**What**: D-41 says the memo is reserved "on the first linear monochrome
draw" and "the nearest and linear geometry on the first axis-aligned draw of
each interpolation". The linear geometry half is true. The other two are not:

1. Sequence A. The first axis-aligned nearest draw is an interaction and
   reserves no nearest geometry. The settled draw after it does.
2. Sequence B. A masked settled aligned nearest draw reserves no nearest
   geometry. It is reserved on the first unmasked settled frame, which the
   session reaches mid-stack when the page disables the mask
   (`apply_mask_to_raster`, `crates/ocelli-wasm/src/session.rs:978-990`) or
   when a frame with no mask follows a masked one (`:1420-1426`). Neither is
   named among D-41's triggers or its cost sentence's examples.
3. Sequence C. The first linear monochrome draw, masked with the Stops
   colormap, reserves no memo. It is reserved on the first linear
   monochrome draw that is not masked Stops.

The plan's Deviations paragraph adds "Each is reserved once and reused", and
sequence F linear shows the linear geometry reserved at 32 columns and then
grown to 64 (`alloc` 2 to 4), which D-41 itself correctly calls a growth.

**Why it is wrong**: a false sentence in the deviation register.
`docs/hld/17-cache-and-allocation.md:33` requires pre-sizing at viewport
creation, and D-41 exists so a reader can enumerate every frame on which the
CPU draw may grow `WebAssembly.Memory`. Sequence B is a mid-playback
reservation the row does not let a reader find. This is the same class as
pass 4 D1, and pass 4's own suggested wording ("the geometry on the first
axis-aligned draw") carried the nearest half of the error into the fix.

**Evidence**: probe `p5_sequences`, rows A, B, C and F in the table above.

**Scope and regression**: present on the current tree. No pixel is wrong and
no per-frame allocation exists (sequence D). Text fix only: the nearest
geometry is reserved on the first settled, unmasked, axis-aligned nearest
monochrome draw, the linear geometry on the first axis-aligned linear draw
of either colour kind, the memo on the first linear monochrome draw that is
not masked Stops, and the plan's "Each is reserved once" becomes "each is
reserved on first use and grows only for a larger extent".

### D2, the new test took the thin-extent test's doc comment

**Where**: `crates/ocelli-render/src/cpu.rs:4153-4164`.

**What**: the new `#[test] fn
linear_mono_is_byte_identical_on_a_flipped_minified_view` was inserted
between the doc comment of
`linear_mono_is_byte_identical_on_thin_and_one_axis_integer_extents` and
that test's `#[test]`. The `///` block ("The linear draw's edge guards ...
An 8 by 4 source with 0.9 by 1.0 mm spacing ... A 2 by 8 source drawn into a
one-column device ...") now documents the flipped 64 by 64 test, which uses
neither extent, and the thin-extent test at `:4188` has no doc comment.

**Why it is wrong**: a doc comment that describes the wrong function is a
false claim in prose (microscope severity table). The block is the only
place that says why the thin-extent cases are reachable, and it is now
attached to a test it does not describe.

**Evidence**: `sed -n 4150,4192p crates/ocelli-render/src/cpu.rs`, and the
pass 4 to pass 5 tree diff, where the `+#[test]` hunk starts after the
`/// canvas.` line.

**Scope and regression**: present on the current tree, test code only. Move
the new test above the `///` block (or below the thin-extent test). No
behaviour change.

## Smells

None.

## Nitpicks

### N1, `allocations()` rustdoc omits the preset table from its uncounted first builds

`cpu.rs:1087-1096` lists source scratch, the monochrome geometry, the linear
geometry and the display memo as first builds that are not counted. The
preset table's first reservation is also uncounted (`take_value_table`,
`cpu.rs:2022-2038`, documents this itself), so the list is incomplete. It
also says the geometry "allocates its buffers once", which a first build on
a rotated view does not do (sequence E, cap0), though the next sentence
covers the later growth.

## Verified clean

- **Mirrored carry guard.** MIRROR is now red on the shipped suite through
  the new test. The test reaches the mirrored branch with a minified
  step of two columns, the case pass 4 S1 named.
- **Pass 4 sequences.** Rotated-then-aligned and interaction-then-settled
  allocate where D-41 now says, for both interpolations. Linear never
  reserves the table.
- **Steady state.** Six settled linear draws with alternating flip at one
  canvas leave `allocations()`, the memo and the geometry capacity
  unchanged (sequence D).
- **D-41 sizes and the D-40 row.** 786,432 bytes is 98,304 entries of 8
  bytes, matching `render-graph.md`'s `[-32768, 65536)`. D-40 matches
  `blit_presented` (`canvas.rs:3005-3052`), which builds the view from
  `wasm_bindgen::memory()`'s `buffer` per call and retains nothing in
  `Publication`.
- **`TableIdentity`.** Covers colormap, the resolved inversion, the modality
  LUT or rescale bits and the VOI LUT or window bits with output range.
  `PresentationTransform` holds only the shape and the VOI's range, so
  nothing the table reads is missing.
- **`View::cache_key`.** All fourteen `View` fields (`view.rs:84-97`).
- **Geometry fill.** `MonoGeometry::fill` passes `target` as the device
  extent to `css_of`, which equals the device because `gate` refuses a
  settled target that is not the device (`cpu.rs:1767-1771`).
- **CornerCarry rustdoc** now names the mirrored row. Plan risk bullet
  (`:1327-1329`) and resolved decisions (`:1484-1486`) name D-41.
- `deviation_check.py` OK, 41 rows.

## Limitations and handoff

- No `bin/ocelli.sh gate`, oracle, corpus, clippy or wasm build run. The
  present harness and the exhaustive floor test were not re-run because
  their files are unchanged since passes 2 and 3.
- Sequence B's session triggers were read in `session.rs`, not executed
  through the wasm exports. The probes are native.
- Colour nearest draws were read, not probed.
- D1 and D2 are text and placement fixes. Both need a fresh pass. This is
  not sprint readiness.
