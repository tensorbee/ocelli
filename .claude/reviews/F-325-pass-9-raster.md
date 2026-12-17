# F-325 review, pass 9, raster area

**Reviewed**: staged tree `339e36722679a955c6c634ec20dadfc1c61b0689`
(`git write-tree` in `/data/projects/ocelli-wt/f325` at the start and at the
end of this pass), read as `git diff --cached 5b0ca350`. No unstaged tracked
change (`git diff --quiet` exit 0). Changes since pass 8's tree `7aa50b13`
were read as `git diff 7aa50b13 339e3672`. In this area they are wording only:
`render-graph.md:721`, the plan at `F-325-design.md:699-706` and the sweep
test's rustdoc at `cpu.rs:4288-4291`. Every probe and mutation ran in an rsync
copy at `/tmp/claude-1000/s/417646698672/scratchpad/p9-raster` with its `.git`
link removed and every `.rs` touched,
`CARGO_TARGET_DIR=/data/projects/ocelli/target/p3-raster`, `-j 2`. Each
mutation was restored from the worktree's file and checked with `diff -q`.
The copy was deleted at the end.

**Author / reviewer**: author recorded as Atul Sharma. Reviewer is this
independent pass, an AI agent in the same harness. It authored none of the
diff, none of the remediation and none of passes 1 to 8.

**Result**: 1 defect, 0 smells, 0 nitpicks.

## Acceptance challenged

- **The new rustdoc sentence, `cpu.rs:4288-4291`.** "Each of the carry's
  neighbour flag equality comparisons turns this red when it is removed" was
  re-executed: each of the four `==` flag conjuncts (`:413`, `:415`, `:421`,
  `:438`) replaced by `true` turns
  `linear_mono_is_byte_identical_on_every_small_extent` red. True.
- **"the mirrored arm's two remaining flag checks being redundant".**
  Challenged with an independently derived case pass 8's argument excluded,
  a non-finite display at the carried corner. Pass 8 argued redundancy for "a
  real finite value". The new sentence drops that qualifier. Found false for
  one of the two checks, D1.
- **Pass 8 N1 closure.** `render-graph.md:721` now says "draw-wide corner
  carry". The carry is built once per draw (`cpu.rs:2248`, `carry: None`) and
  `linear_rows` (`cpu.rs:2314-2364`) walks every row without resetting it.
  True. The plan's "the next pixel drawn" (`F-325-design.md:699`) is true for
  the same reason. Closed.
- **Pass 8 N3 closure.** The plan's "each neighbour flag equality comparison
  is pinned" (`F-325-design.md:705-706`) is true by the four mutations above.
  Closed, with the rustdoc's added clause now carrying D1.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `cargo test -p ocelli-render --lib --test cpu --test cpu_cache_identity -j 2` | copy of `339e3672`, unmodified | executed now | lib 176 passed 13 ignored, cpu 42, cpu_cache_identity 41, exit 0 |
| `cargo test -p ocelli-viewport -j 2` | copy, unmodified | executed now | lib 9, commands 16, coordinates 6, cursor 5, link 14, placement 8, presentation 10, ring 2, scroll 6, snapshot 22, exit 0 |
| `cargo test -p ocelli-wasm --lib -j 2` | copy, unmodified | executed now | 152 passed 2 ignored, exit 0 |
| Sweep test under each flag `==` conjunct set to `true`, `cpu.rs:413`, `:415`, `:421`, `:438` | copy, restored after each | executed now | red each |
| Probe `p9_probe_nan_mirrored` added to `linear_identity` (sources 2..=12 by 2..=4, NaN in every third column at three phases, css widths 2 to 12, zoom 1, 0.5, 0.6, 2/3, 0.75, 1.5, 3, both horizontal flips, compared through `pinned_case` to `reference_mono_linear`) | copy, unmodified code | executed now | passed. Shipped code matches the reference on NaN samples |
| Same probe, mirrored arm `&& column.neighbour` (`cpu.rs:440`) set to `true` | copy, restored | executed now | **red**: `4x3 phase 1 css 9 zoom 0.5 flip true`, one pixel 0 where the reference writes 20. The whole existing linear_identity module stayed green |
| Same probe, mirrored arm `&& carry.column_neighbour` (`cpu.rs:439`) set to `true` | copy, restored | executed now | green, redundant as claimed |
| `cpu-canvas.mjs` harness, wasm build, profiler markers | unchanged since pass 8 | prior receipts (pass 8) | not re-run |

## Defects

### D1, the sweep rustdoc calls a load-bearing mirrored-arm check redundant

**Where**: `crates/ocelli-render/src/cpu.rs:4289-4290`, "the mirrored arm's two
remaining flag checks being redundant". The two checks are
`carry.column_neighbour` (`:439`) and `column.neighbour` (`:440`).

**What**: `carry.column_neighbour` is redundant. `column.neighbour` is not.
When the mirrored arm fires with `column.neighbour` false, the current pixel's
`p10` and `p11` are filled from `carry.p00` and `carry.p01`, the real displays
of texel `c + 1`, where the per-corner path (`reference_mono_linear`,
`blend_points`' `optional_neighbour`) uses `0.0`. The weight is `0.0`, and
`0.0 * x` is `0.0` only for finite `x`. A NaN display there makes the blend
NaN, the preset address falls to step 0 (`colour.rs:668-670`), and the pixel
is black where the reference draws a grey.

**Why it is wrong**: a claim in prose that is false is a defect under
`microscope.md`'s severity table. This one is the instruction a later
maintainer will follow: the sentence says the check can go, removing it is a
quietly wrong pixel, which `CLAUDE.md` names as the dangerous defect, and no
existing test would notice (the sweep's `windowed_samples` and every other
`linear_identity` fixture are finite).

**Evidence**: the probe and mutation rows above. A NaN display is reachable,
not hypothetical: `raster_into` and `raster_mono_into` accept any `Stored`
(`accept_mono_count` checks only the count, `cpu.rs:1650-1656`), the f32 wire
of `Session::commit_frame` (`session.rs:424`) stores caller words unchecked,
and `last_frame_recovers_exact_wire_bytes` (`session.rs:3460-3468`) pins a NaN
payload and both infinities surviving that path. A finite stored sample
cannot produce a NaN display through the window functions, so NaN input is
the trigger (an infinite stored sample under a zero rescale slope would be the
other, if a zero slope is admitted).

**Scope and regression**: shipped behaviour is correct, the defect is the
sentence. Present on `339e3672` only, introduced by the post-pass-8 rewording,
pass 8's own text kept the finite qualifier. The plan does not repeat the
claim. Smallest fix: say only `carry.column_neighbour` is redundant and that
`column.neighbour` keeps a non-finite carried display out of a zero-weight
corner. Smallest regression: one `pinned_case` with a NaN column under a
mirrored half-scale view, for example the failing label above (4 by 3 source,
NaN where `column % 3 == 1`, css 9 by 4, zoom 0.5, horizontal flip), which
turns red when `:440` is removed.

## Smells

None.

## Nitpicks

None new. Pass 8 N2 (`View::cache_key`'s `fitted` entry pinned by no test)
was not re-examined and stands as carried.

## Verified clean

- The four flag `==` conjuncts in the carry, by mutation against the sweep.
- "draw-wide" in `render-graph.md:721` and "the next pixel drawn" in the plan,
  against `cpu.rs:2248` and `linear_rows`.
- The shipped carry against the per-corner reference on NaN-bearing frames
  over flips, magnification and minification, by the probe on unmodified
  code.
- `CornerCarry`'s rustdoc (`cpu.rs:245-257`) against the three arms. It makes
  no redundancy claim.
- The area's Rust suites on the fresh copy: `ocelli-render` lib, `cpu`,
  `cpu_cache_identity`, all of `ocelli-viewport`, `ocelli-wasm` lib.
- Pass 8's remaining tables (memo, geometry keys, `TableIdentity`,
  generation checks) cover code unchanged since `7aa50b13` and were not
  re-mutated.

## Limitations and handoff

The TypeScript side of the area (`cpu-canvas.mjs`, the `stack.mjs` profiler)
and the wasm build are unchanged since pass 8 and were not re-run. No GPU or
browser was exercised. D1 goes to implementation, then a fresh pass on the
rewritten sentence and any new test.
