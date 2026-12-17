# F-325 review, pass 8, raster area

**Reviewed**: staged tree `7aa50b13fce9a6cf3af541e8f654779d638c22d3`
(`git write-tree` in `/data/projects/ocelli-wt/f325` at the start and at the
end of this pass), read as `git diff --cached 5b0ca350`. No unstaged tracked
change (`git diff --quiet` exit 0). Every probe and mutation ran in an rsync
copy at `/tmp/claude-1000/s/417646698672/scratchpad/p8-raster` with its
`.git` link removed and every `.rs` touched,
`CARGO_TARGET_DIR=/data/projects/ocelli/target/p3-raster`, `-j 2`. Each
mutation was applied to one line by a script that checked the anchor occurred
once on that line and restored the original file after the run. At the end
`diff -rq` of the copy's `crates` against the worktree's reported no
difference in any source file. The copy and the mutation script were then
deleted.

**Author / reviewer**: author recorded as Atul Sharma. Reviewer is this
independent pass, an AI agent in the same harness. It authored none of the
diff, none of the remediation and none of passes 1 to 7.

**Result**: 0 defects, 0 smells, 3 nitpicks.

## Acceptance challenged

- **Pass 7 S1 closure.** The new test
  `linear_mono_is_byte_identical_on_every_small_extent` (`cpu.rs:4292`) was
  run against each of the carry's fourteen guard conjuncts replaced by `true`,
  the three named in pass 7 S1 included. Each named one is now red.
- **Pass 7 D1 closure.** `benchmarks.md:503-505` now says the F322 line
  reports the draw, building the transient `Uint8ClampedArray` view and
  `ImageData` over the presented bytes, and putImageData. Checked against
  `packages/core/browser/stack.mjs:399-428`: on the current glue `copyStart`
  precedes the view constructor and `copyEnd` follows the `ImageData`
  constructor, so the second number brackets exactly those two. All four
  markers the profiler's else branch asserts occur once each in
  `packages/wasm/dist/ocelli_wasm.js` (grep count 1 for the view, the
  `ImageData`, putImageData and `publishCpuCanvas`). Closed.
- **Pass 7 N1 closure.** "never serves a corner from another source row" is
  in `render-graph.md:724`, the plan at `:703-704` and the thin-extent test
  rustdoc at `cpu.rs:4188`. No "crosses a row" or "cross rows" remains in
  `docs`, the plan or `crates/ocelli-render`. Closed, with the residue in N1
  below.
- **Every other cache guard in the linear and nearest monochrome draws, by
  mutation**: the corner memo's epoch and texel keys, both geometry caches'
  key comparisons, each of the five `GeometryKey` fields, each of the
  fourteen `View::cache_key` entries, the value table's identity comparison,
  each scalar field of `TableIdentity`, and the three generation checks in
  the nearest draw (`shaded_cached`, the Stored repeat-one loop and the
  Compact repeat-one loop).

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `cargo test -p ocelli-render --lib --test cpu --test cpu_cache_identity -j 2` | copy of `7aa50b13`, unmodified | executed now | lib 176 passed 13 ignored, cpu 42, cpu_cache_identity 41, exit 0 |
| Same command, `--no-fail-fast`, under each mutation below | copy, reverted after each | executed now | see the two tables that follow |
| `cargo test -p ocelli-viewport -j 2` with `cache_key`'s `fitted` entry set to `0` | copy, reverted | executed now | all green, exit 0 |
| grep of the four profiler markers in `packages/wasm/dist/ocelli_wasm.js` | worktree build of 2026-12-17 00:21 | executed now | one each |
| `cpu-canvas.mjs` harness, wasm build | files unchanged since earlier passes | prior receipts | not re-run |

Carry and memo mutations, `cpu.rs`, each conjunct replaced by `true`:

| Line | Conjunct | Result | Red tests |
|------|----------|--------|-----------|
| 412 | same-texel arm `carry.row == row.index` | red | small extent, thin and one axis |
| 413 | same-texel arm row flag `==` | red | small extent, thin and one axis |
| 414 | same-texel arm `carry.column == column.index` | red | 9 tests, random views among them |
| 415 | same-texel arm column flag `==` | red | small extent, thin and one axis |
| 420 | forward arm `carry.row == row.index` | red | small extent only |
| 421 | forward arm row flag `==` (pass 7 S1) | red | small extent only |
| 422 | forward arm `carry.column_neighbour` (pass 7 S1) | red | small extent only |
| 423 | forward arm `column.neighbour` | red | small extent, one more |
| 424 | forward arm adjacency | red | 9 tests |
| 437 | mirrored arm `carry.row == row.index` | red | small extent only |
| 438 | mirrored arm row flag `==` (pass 7 S1) | red | small extent only |
| 439 | mirrored arm `carry.column_neighbour` | **green** | none |
| 440 | mirrored arm `column.neighbour` | **green** | none |
| 441 | mirrored arm adjacency | red | 9 tests |
| 514 | memo `entry.epoch == self.epoch` | red | `the_linear_corner_memo_is_not_served_across_draws` |
| 515 | memo `entry.texel == texel` | red | 5 tests |

Key mutations:

| Where | Mutation | Result |
|-------|----------|--------|
| `cpu.rs:1864` | nearest geometry `geometry.key == Some(key)` to `geometry.key.is_some()` | red, cpu 2 and cpu_cache_identity 5 failed |
| `cpu.rs:1906` | the same in the linear geometry | red |
| `cpu.rs:144-148` | each `GeometryKey` field (view, source, target, device, dpr) set constant, five runs | red each |
| `view.rs:216-229` | each `cache_key` entry set to `0`, fourteen runs | red for thirteen, **green for `fitted` (`:226`)** |
| `cpu.rs:1988` | `self.table_key == Some(identity)` to `self.table_key.is_some()` | red |
| `cpu.rs:3026`, `:3158`, `:3199` | each generation check to `true`, three runs | red each |
| `presentation.rs:329-356` | `TableIdentity` slope, intercept, centre, width, function, ymin, ymax, colormap, inverts each set constant, nine runs | red each |

The two green carry conjuncts are redundant, not findings. In the mirrored
arm the reused values are `carry.p00` and `carry.p01`, which every arm writes
from a real corner read of the carry's own texel and row. When
`column.neighbour` is false the corner they fill has weight zero, so a real
finite value there can change only the sign of a zero sum, which
`linear_rows`' rustdoc already states cannot move the preset address.
`carry.column_neighbour` does not touch either value. Pass 7 reached the same
conclusion by the same mutation.

`LutIdentity`'s descriptor fields beside `identity` were not mutated. The
identity is process-wide unique, so they are redundant by construction.

## Defects

None.

## Smells

None.

## Nitpicks

### N1, "per-row corner carry" survives pass 7 N1's fix

`docs/lld/render-graph.md:721` still opens "A per-row corner carry". The
carry is created once per draw (`cpu.rs:2248`, `carry: None`) and survives a
target row boundary, which the new sweep's own rustdoc says ("a carry that
survives a target row", `cpu.rs:4285`) and which the forward and mirrored
arms' row-flag mutations above depend on. The plan's "so the next pixel in
the row reuses them" (`F-325-design.md:699-700`) reads the same way. The
clause pass 7 named was fixed. The adjective beside it was not. No behaviour
depends on it.

### N2, `View::cache_key`'s `fitted` entry is pinned by no test

`crates/ocelli-viewport/src/view.rs:226`. Setting it to `0` leaves
`ocelli-render`'s three targets and all of `ocelli-viewport` green. It is not
dead: `anchor` (`view.rs:404-410`) uses the image centre when unfitted and
the stored anchor when fitted. But every public mutator that sets `fitted`
also writes an anchor of half the canvas and a fit scale from the canvas, and
`View::decode` forces anchor `(0, 0)` and scale `1` when unfitted, so two
views equal in the other thirteen entries and differing in `fitted` arise
only from a snapshot JSON hand-edited to `fitted: true`, anchor `(0, 0)` and
`fit_scale: 1`. Restoring that over an unfitted view with otherwise equal
fields would, under the mutation, serve the unfitted map. Too contrived to be
a smell. A unit test that decodes such a record and compares the two keys
would pin it.

### N3, the sweep's rustdoc says every neighbour comparison goes red

`cpu.rs:4286-4289`: "Each of the carry's row and column neighbour
comparisons turns this red when it is removed". True of the four `==`
comparisons and of the forward arm's two flag conjuncts. The mirrored arm's
two flag conjuncts (`:439`, `:440`) stay green and are redundant as shown
above. The plan's "so each neighbour comparison is pinned" (`:704-705`) has
the same scope. Accurate if "comparison" means `==`. Naming the two
defensive conjuncts would remove the ambiguity for the next reviewer.

## Verified clean

- All of pass 7's three findings closed, each by the evidence above.
- The carry's fourteen guard conjuncts: twelve pinned, two redundant with a
  stated reason.
- The corner memo: both keys pinned, the epoch by the window-change test and
  the texel by the aliasing test plus four reference comparisons.
  `next_linear_epoch`'s wrap reset (`cpu.rs:1933-1943`) was read, not
  mutated: reaching it needs 2^32 draws.
- Both geometry caches' key comparisons, all five `GeometryKey` fields and
  thirteen of fourteen `cache_key` entries pinned. `LinearGeometry::rebuild`
  clears the key before `fill` and restores it only on success, so a failed
  rebuild cannot be served. The rotated fill leaves `fractional_columns`
  false, which only disables the carry.
- The nearest draw's value table: the identity comparison, all nine scalar
  identity fields and all three generation checks pinned.
- `canvas.rs` `blit_presented`, the D-40 row, `viewport.md`'s Present
  bullet, `feature-availability.md`'s `CpuRaster` row and the D-41 row read
  again against the code. No new disagreement.

## Limitations and handoff

- No `bin/ocelli.sh gate`, oracle, corpus, clippy or wasm build. The present
  harness was not re-run, its files being unchanged since earlier passes.
- All mutations are native. None was driven through the wasm session
  exports. `ocelli-wasm` tests were not run under any mutation.
- The sweep runs at DPR 1 only. Fractional DPR is covered by the pinned
  cases at 1.5, not by the sweep.
- Colour linear and masked Stops linear draws were read, not mutated.
- This is a clean bounded review of the raster area. It is not sprint
  readiness.
