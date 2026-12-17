# F-325 review, pass 10, raster area

**Reviewed**: staged tree `f98b45e8f7cb3fc46f2f7d6a73272a9193b82cc9`
(`git write-tree` in `/data/projects/ocelli-wt/f325`), read as
`git diff --cached 5b0ca350`. No unstaged tracked change (`git diff --quiet`
exit 0). Changes since pass 9's tree `339e3672` were read as
`git diff 339e3672 f98b45e8`. Outside the three pass-9 review files the only
change is `crates/ocelli-render/src/cpu.rs`: the sweep rustdoc at `:4287-4292`
and the new test `linear_mono_is_byte_identical_with_non_finite_samples` at
`:4355-4401`. Every probe and mutation ran in an rsync copy at
`/tmp/claude-1000/s/417646698672/scratchpad/p10-raster` with its `.git` link
removed and every `.rs` touched, `CARGO_TARGET_DIR=/data/projects/ocelli/target/p3-raster`,
`-j 2`. Each mutation was restored from the worktree's file and checked with
`diff -q`. The copy was deleted at the end.

**Author / reviewer**: author recorded as Atul Sharma. Reviewer is this
independent pass, an AI agent in the same harness. It authored none of the
diff, none of the remediation and none of passes 1 to 9.

**Result**: 0 defects, 0 smells, 0 nitpicks.

## Acceptance challenged

- **Pass 9 D1 closure, the rustdoc's two claims.** "The mirrored arm's
  `column.neighbour` check is pinned by
  `linear_mono_is_byte_identical_with_non_finite_samples`": with `:440` set to
  `true` the new test goes red (one pixel 0 where the reference writes 57) and
  it is the only red test, so the sweep alone does not pin it and the
  attribution is exact. "its `carry.column_neighbour` check is redundant":
  with `:439` set to `true` all of ocelli-render lib, `cpu` and
  `cpu_cache_identity` stay green. Both true. Closed.
- **The new test's rustdoc against the code and the reference.** "reads no
  right neighbour" when the column fraction is zero: `AxisFootprint::neighbour`
  is "Whether the fraction is non-zero" (`cpu.rs:186`). "the reference blends
  a 0.0 there at zero weight": `optional_neighbour` returns `(0.0, None)` on a
  zero fraction (`interpolation.rs:272-273`). "NaN fills every third column at
  each phase": the predicate is `(index % columns + phase) % 3 == 0` over
  phases 0 to 2, a column predicate. "minifying, unit and magnifying zooms and
  both horizontal flips": zooms 0.5 to 3 including 1, `flip` in both values.
  "The f32 commit path stores a caller's NaN samples unchecked":
  `last_frame_recovers_exact_wire_bytes` (`session.rs:3452` onward) still pins
  a NaN payload and both infinities through that path. All true.
- **Other carry or corner-memo checks that matter only for non-finite
  samples.** Every remaining conjunct and zero-weight placeholder guard in
  `LinearMono::pixel` and both memo keys were mutated. None is finite-redundant
  and unpinned, table below.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `cargo test -p ocelli-render --lib --test cpu --test cpu_cache_identity -j 2` | copy of `f98b45e8`, unmodified | executed now | lib 177 passed 13 ignored, cpu 42, cpu_cache_identity 41, exit 0 |
| `cargo test -p ocelli-viewport -j 2` | copy, unmodified | executed now | every target ok, exit 0 |
| `cargo test -p ocelli-wasm --lib -j 2` | copy, unmodified | executed now | 152 passed 2 ignored, exit 0 |
| `cargo clippy -p ocelli-render --all-targets -j 2 -- -D warnings` | copy, unmodified | executed now | exit 0 |
| mirrored `&& column.neighbour` (`:440`) to `true` | copy, restored | executed now | red, only `..._with_non_finite_samples` |
| mirrored `&& carry.column_neighbour` (`:439`) to `true` | copy, restored | executed now | green everywhere, redundant as documented |
| forward `&& column.neighbour` (`:423`) to `true` | copy, restored | executed now | red: thin extents, every small extent, non-finite |
| forward `&& carry.column_neighbour` (`:422`) to `true` | copy, restored | executed now | red: every small extent (finite bytes 86 vs 167), non-finite |
| forward `p11` guard `if row.neighbour` (`:429`) to `if true` | copy, restored | executed now | red: thin extents, every small extent, non-finite |
| mirrored `p01` guard `if row.neighbour` (`:447`) to `if true` | copy, restored | executed now | red: every small extent, non-finite |
| fallback `p10`, `p01`, `p11` guards (`:456`, `:461`, `:466`) to `if true` | copy, restored | executed now | red each, including the pinned cases |
| memo `entry.epoch == self.epoch` (`:514`) to `true` | copy, restored | executed now | red: `the_linear_corner_memo_is_not_served_across_draws` |
| memo `entry.texel == texel` (`:515`) to `true` | copy, restored | executed now | red: five linear_identity tests including the aliasing and above-u32 memo tests |
| four flag `==` conjuncts against the sweep | pass 9 | prior receipt | red each, not re-run, lines unchanged since |
| `cpu-canvas.mjs` harness, wasm build, profiler markers | unchanged since pass 8 | prior receipts (pass 8) | not re-run |

## Defects

None.

## Smells

None.

## Nitpicks

None new. Pass 8 N2 (`View::cache_key`'s `fitted` entry pinned by no test)
was not re-examined and stands as carried.

## Verified clean

- Both redundancy and pinning claims in the sweep rustdoc, by mutation.
- The new test's rustdoc, sentence by sentence, against `AxisFootprint`,
  `optional_neighbour`, the sample predicate and the session's NaN receipt.
- Every check in `LinearMono::pixel` other than the four flag `==` conjuncts
  pass 9 covered, and both corner-memo keys, by mutation. Only `:439` stays
  green, and it is the one the rustdoc calls redundant.
- The plan's carry paragraph (`F-325-design.md:698-706`) and
  `render-graph.md:721-724` make no claim the new test changes.
- The area's Rust suites and clippy on the fresh copy.

## Limitations and handoff

The JS side of the area (`cpu-canvas.mjs`, `stack.mjs` profiler) and the
wasm build were not re-run because nothing there changed since pass 8. No
GPU path was exercised. The non-finite test covers NaN in columns only. A
NaN confined to one row is not swept, but every row-placeholder guard is
already red under finite samples by the edge-read error, so no row check is
NaN-only. This is a clean bounded pass of the raster area, not sprint
readiness.
