F-203 slice C2b, pass 3: 2 defects, 4 smells, 4 nitpicks.

Verdict: not clean.

Reviewed HEAD 6ec43779 in `ocelli-wt/f203c` against
`.claude/reviews/F-203-sliceC2b-pass-2.md` and the section "Lead rulings
after slice C2b review pass 2" of `.claude/plans/F-203-design.md`. This is a
review only and nothing was fixed. Every mutation was applied in place, run
and restored with `git checkout`. The base comparison in D2 checked out the
four HEAD~1 files and restored them from HEAD. `git status` shows only this
file beside the untracked `.venv` and `node_modules` that were already
there, and no `target/` was left inside the worktree.

## Part (a), the pass 2 findings

| Finding | State | Evidence |
|---|---|---|
| D1, stored rows and `rebind_stored` | Closed for the volume module, see D1 below | `register_volume_row` calls `register_stored` at the cell's extent (`volume.rs:3111`), and `rebind_volume_row` calls `rebind_stored` (`volume.rs:3142`). Both match `graph.rs:2197` and `graph.rs:2646`, and `rebind` would answer `StoredNeedsRebind` (`graph.rs:2579`). Mutating the rebind back to `rebind` turned `the_recovery_rebind_does_not_refuse_stored_needs_rebind` red. Mutating the registration back to `register` with a 1 by 1 source turned all 3 GPU rows red. But the call is made from code that every non-volume wasm32 build compiles, D1. |
| D2, configure before bind | Closed by reading | Both bind paths configure first: `volume_rebind_surface` at `canvas.rs:372` then `:380`, and `attach_with_context` at `canvas.rs:479` then `:520`. No third `bind_surface` call exists in `crates/ocelli-wasm`. `gpu_surfaces` lists every cell with no tier C slot and a retained canvas (`volume.rs:1374`), so a plane-less GPU cell is re-attached. The untestability claim is judged in N3. |
| D3, tier C resize | Closed, see N2 | The resize reads the publication's extent and calls `retain` again when it moved (`volume.rs:3327`), before the blit. The wasm32 volume `cargo check` and `bin/ocelli.sh wasm-volume` print no `ocelli-wasm` warning, so the `extent` warning is gone because the field is read. |
| S1, presented only on a drawn tick | Closed at all four sites, see S2 | `show_plane`, `set_window`, the GPU resize and `reshow_gpu` each return `tick_presented(...)` and refuse `DeviceLost` by name. Every push site checks the answer. Making `tick_presented` ignore the outcome turned `a_presented_event_follows_only_a_drawn_tick` red. |
| S2, signed flag and limit | Closed | Flipping the call site's `== Signed` turned `the_volume_automatic_window_reads_the_padding_range_limit` red. Dropping the limit in `padding_bounds` turned it red too. The hand values are checked below. |
| S3, one selection rule | Closed, see S3 and N1 | The volume route calls `ocelli_pixel::series_sample` (`volume.rs:885`), the function `examples/folder-viewer/src/series_window.rs:283` calls. It tests each slice's staged stack position, not its spatial rank (`volume.rs:938`). A grep for `series_sample`, `AUTO_WINDOW_SERIES_FRAMES` and `/ (sampled - 1)` finds no second sampling rule. Mutating the test to `sampled.contains(&sorted)` turned both S3 tests red. |
| N1 to N3 | Closed | N1 is the reworded probe doc. N2 says 108. N3 runs `worker.resize_cell` before `resize_offscreen_canvas`. |
| pollster | Closed | It appears only under `[dev-dependencies]` of `ocelli-wasm` and `ocelli-render`, through the workspace pin `pollster = "0.4"`. A dev-dependency links into no library or wasm build. |

## Part (b), new findings

### Defects

**D1. `crates/ocelli-wasm/src/canvas.rs:512`. The default render module, the video module and the mpeg2 module no longer compile for wasm32.** This fix round introduced it.
- **The cause.** `mod canvas` compiles under
  `all(target_arch = "wasm32", feature = "render-worker")` (`lib.rs:42-43`).
  `mod volume` compiles only under `volume-worker` (`lib.rs:77-78`).
  `attach_with_context` is not gated, and it now calls
  `crate::volume::register_volume_row`.
- **The measurement.** At HEAD:
  - `cargo check -p ocelli-wasm --target wasm32-unknown-unknown` answers
    `E0433 cannot find volume in crate` at `canvas.rs:512`, plus an
    unused-import warning for `DeviceState` and `Recovered` at
    `canvas.rs:13`.
  - The video-worker wasm32 clippy line, with its unstable-apis cfg,
    fails the same way.
  - At HEAD~1 the default build finished clean.
- **The effect.** `bin/ocelli.sh wasm` builds the shipped render module
  first, so `gate wasm` is red in `--floor` and `--sprint`. The video and
  mpeg2 modules fail the same way.
- **A second effect, once the build is fixed.** The render worker's stack
  path shares `attachOffscreenCanvas`. A plain cfg on the call would leave
  that path with no registration. Moving the stored registration into the
  shared path would change the stack worker's rows from `register` to
  `register_stored`, which no stack story asked for.
- **Why no test sees it.** Every host test compiles `canvas` out, and the
  commands this round ran cover only the volume build.
- **Fix.**
  - Keep the volume row's registration on the volume module's own attach
    path, behind `volume-worker`.
  - Keep the render worker's `register` path as it was at HEAD~1.
  - Run the default, video and mpeg2 wasm32 builds before handing back.

**D2. `bin/ocelli.sh:473-475`, the `wasm` gate's volume-worker wasm32 `--no-deps` clippy line. It is red on this branch with 4 errors. One is new in this round, and the gate is green on the sprint tip only because that line does not exist there.**
- **At HEAD**, 4 errors:
  - `redundant_closure` at `canvas.rs:211`
  - `question_mark` at `canvas.rs:512`, which is the new `match` around
    `register_volume_row`
  - `indexing_slicing` at `volume.rs:1996`
  - `indexing_slicing` at `volume.rs:1999`
- **At HEAD~1**, 4 errors. The 3 that persist are the `redundant_closure`
  (then `:212`) and the two indexings (then `:1934` and `:1937`). The fourth
  was `dead_code` on `extent` (`volume.rs:3027`), which this round fixed.
- **The implementer's claim** that the 4 errors exist at the base is
  therefore 3 of 4 true. The `question_mark` error is this round's.
- **The gate.**
  - `gate wasm` is in both `--floor` and `--sprint`, since `bin/ocelli.sh`
    leaves it out of `NOT_IN_FLOOR`.
  - The sprint tip `b017cf1b` has no `volume-worker` feature and no
    volume clippy line.
  - Its video-worker and mpeg2-worker wasm32 clippy lines, run on the
    sprint tip, finished clean.
  - So the red is this branch's alone. All 4 errors are in F-203's own
    code, and the three older ones came from earlier F-203 slices.
- **Fix.** Clear all four. Do not defer them to the base, because the
  merge brings this line and its errors to the sprint.

### Smells

**S1. `volume.rs:7446`, `:7478` and `:7570`. The three new GPU rows are `#[ignore]`d in `ocelli-wasm`, and no gate runs them.**
- `gate gpu` runs `cargo test -p ocelli-render -- --ignored` and the
  oracle's `gpu_candidate` (`bin/ocelli.sh:667-669`). `ocelli-wasm`'s
  ignored rows run in no profile, `--sprint` included.
- The evidence for D1 and S1 of pass 2 is therefore rows that only a
  reviewer runs by hand. They pass on this host: a real adapter resolved and
  all three passed.
- **Fix.** Add `cargo test -p ocelli-wasm --no-default-features --features
  volume-worker --lib -- --ignored --test-threads=1` to the `gpu` arm, with
  its `--list` text.

**S2. `volume.rs:3161-3170`. The dirt half of `tick_presented` is watched by nothing.**
- The doc's own reason for it: a surface that yields no texture keeps its
  dirt while another viewport submits.
- Replacing the dirt read with `true` left all 3 GPU rows green. The test
  covers only a submitted frame, a `Noop` and a `DeviceLost`. The `Noop`
  answer already comes from the `Submitted` check.
- **Fix.** Add one row where the viewport keeps its dirt under `Submitted`,
  for example two registered rows where only the other one can encode, and
  assert `false`.

**S3. `volume.rs:938-961`. The volume route trusts the staged stack positions to be a permutation of `0..dims[2]`. A duplicate or out-of-range position changes the sample set silently.**
- A position that is out of range, or not in `series_sample`, drops that
  slice from the pool.
- A duplicate can push more frames than the pool declared. The extra
  `add_frame` answers `TooManyFrames`, and `let _ =` swallows it. Then the
  first frames in spatial order win, not the stack route's set.
- For example, a caller passing 0 for every slice of a 17-slice series
  pools spatial slices 0 to 15. That gives a different automatic window
  with no refusal, which is the quietly wrong pixel. Slice D is the caller
  that will compute these positions, so the check belongs at this boundary
  before it lands.
- **Fix.** At construct, refuse by name a staged set whose stack positions
  are not exactly `0..dims[2]` once each. Add a fixture with a duplicate
  and one with an out-of-range position.

**S4. `volume.rs:3063` and `:3111`, with `graph.rs:2197` and `:2646`. A bound GPU row with no plane is fully dirty, and every tick paints it white.**
- Both registration and `rebind_stored` leave the row fully dirty.
- `gpu_binding_ready` is `true` for a stack pass (`graph.rs:5237`). So any
  tick, by any cell, encodes that row with `volume_row_pass` over a
  never-uploaded stored texture, which wgpu zero-initialises.
- `voi_linear` (`voi.wgsl:84-90`) with c = 0, w = 1 gives c' = -0.5 and
  w' = 0. Stored 0 is greater than c' + w'/2 = -0.5, so it maps to ymax,
  255. The cell shows white, not the empty cell the page expects.
- **The cases.**
  - A cell whose first `show_plane` refused.
  - The window between a cell's attach and its first draw.
  - D2's own case: the first re-show's tick after a recovery paints every
    plane-less re-attached cell.
- The shape predates this round, since HEAD~1 registered the same neutral
  pass over a 1 by 1 zero source. D2's fix is what makes the recovery path
  reach it, where before it would have met an unconfigured surface.
- **Needs a lead ruling.** Either the row registers clean, or it registers
  with a pass that draws display 0, or the tick skips a stored row that
  holds no upload. Then add a GPU row that asserts the plane-less cell's
  bytes.

### Nitpicks

**N1. `volume.rs:7273` and `:7347`.**
- The S3 ruling asks that the two routes' sample sets and windows be
  asserted equal. The tests assert the windows. The sample sets are
  computed inside the test and never read from the volume route.
- `pooled_window` rebuilds the stack route with `AutoWindowPool`, which is
  sound because it is the same pool, but it does not call
  `series_window.rs`.
- Because the peak is the one slice whose inclusion moves the window, a
  mutation that drops an interior non-peak slice would survive. A second
  peak, or a per-slice distinct value read through the histogram, would
  pin the set.

**N2. `volume.rs:3181` and `:3327`.**
- The D3 test pins `publication_rebuild_extent`, a three-line predicate.
  The fix itself, the `retain` call before the blit, is in wasm32-only glue
  and no test reaches it.
- The tier C branch also sets the canvas width and height before
  `worker.resize_cell`. So a worker refusal leaves the bitmap cleared, the
  N3 shape on tier C.

**N3. `canvas.rs:335-383`. The D2 untestability claim is half true.**
- A native `wgpu::Surface` does need a window handle the harness cannot
  fabricate. `graph.rs:4770-4784` records this, and its sanctioned seam
  `place_surface_bound_for_fixture` is `#[cfg(test)]` inside
  `ocelli-render`, so `ocelli-wasm` cannot reach it.
- But a host seam for the order exists, the same shape as
  `recovery_steps`. The configure, format check, bind and stored rebind
  could be one step list or a function generic over those calls, which a
  host test then pins.
- As it stands the order is checked by reading, and it reads correctly.

**N4. `volume.rs:3131`.** The doc line reads "goes through/// `rebind_stored`".
A line join left a `///` inside the sentence.

## Verified clean

- **The S2 fixture's hand values, recomputed.**
  - 63000 as `i16` is 63000 - 65536 = -2536. 63536 is 63536 - 65536 =
    -2000.
  - Unsigned, PS3.3 C.7.5.1.1.2's inclusive range [63000, 63536] holds the
    63200 samples, so the pool counts 100 values. The ranks over 100 are 1
    and 99, which give 1024 and 2048. The margin pair is 1024.001953125 and
    2047.998046875, the width is 1023.99609375 and the centre is 1536.0,
    LINEAR_EXACT, as pass 2 recomputed.
  - With the flag flipped, the range is [-2536, -2000], which leaves out
    every 63200 sample. With the limit dropped, the range is {63000}. In
    either case 108 values are counted. The upper rank is
    `ceil(99 * 108 / 100) = 107`, which lands on 63200, so the window moves.
  - `padding_bounds` tries `i16` before `u16`, so the unsigned 63000 falls
    through to `u16` as intended. The 16-bit stored depth is under
    `EXACT_STORED_BITS`, so no refusal masks the case.
- **The S3 fixtures, recomputed.**
  - `series_sample(17)` is `k * 16 / 15` for k from 0 to 15. That gives 0
    to 14 and 16, so 15 is left out.
  - With the reversed order `16 - s`, stack position 15 is spatial slice 1,
    the peak.
  - With `(7s + 3) mod 17`, 7s ≡ 12 (mod 17). The inverse of 7 mod 17 is
    5, so s ≡ 60 ≡ 9, the peak.
  - In both tests the spatial selection leaves out slice 15 and pools 255,
    so the two windows differ.
- **No `unsafe`** in the diff.
- **Pixels never leave the worker.** `pkg-volume/ocelli_wasm.d.ts` declares
  49 functions. The page calls no `volume_stage` yet, so the new `stack`
  argument breaks no caller.
- **`ci/wasm-volume-size.json` is absent.**
- **Commands**, all with
  `CARGO_TARGET_DIR=/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/target-f203c-rev`.

  | Command | Result |
  |---|---|
  | `cargo test -p ocelli-wasm --no-default-features --features volume-worker` | 126 lib (3 ignored) plus 5 and 4 pass |
  | the same, `--lib -- --ignored` | 3 pass on this host's adapter |
  | the same with `decode-worker` | 20, 23, 2 and 8 pass |
  | both clippy lines with `--all-targets -- -D warnings` | exit 0, only the vendored `ritk-codecs` warnings |
  | volume-worker wasm32 `cargo check` | exit 0, no `ocelli-wasm` warning |
  | default wasm32 `cargo check` | fails, D1 |
  | volume-worker wasm32 `--no-deps` clippy | 4 errors, D2 |
  | `cargo test -p ocelli-wasm` | 69 plus 5 and 4 pass |
  | `cargo test -p ocelli-render` | 284 pass, 140 ignored |
  | `cargo test -p ocelli-pixel` | 200 pass |
  | `cargo test -p ocelli-folder-viewer --test remote_route` | 5 pass |
  | `cargo fmt --all --check` | clean |
  | `bin/ocelli.sh wasm-volume` | built, no `ocelli-wasm` warning |
  | `python3 scripts/guard_census.py` | exit 0, 0 watched by nothing |
  | `bin/ocelli.sh gate guards` | ALL GREEN |
  | `bin/ocelli.sh gate docs` | ALL GREEN |
  | `python3 scripts/prose_check.py` | clean over 2110 files |

F-203 slice C2b, pass 3: 2 defects, 4 smells, 4 nitpicks. Not clean.
- **The pass 2 findings.** All of them are closed in the volume module.
- **The shipped render module.** It no longer compiles for wasm32, and
  neither do the video and mpeg2 modules, because the shared attach path
  now calls into `mod volume`.
- **The `wasm` gate's volume clippy line** is red on this branch with 4
  errors, one of them new.
- **A lead ruling is needed** on the plane-less GPU row that paints white,
  S4.
