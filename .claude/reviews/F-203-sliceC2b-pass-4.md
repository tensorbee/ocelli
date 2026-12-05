F-203 slice C2b, pass 4: 1 defect, 2 smells, 4 nitpicks.

Verdict: not clean.

Reviewed HEAD 7345a1a6 in `ocelli-wt/f203c` against
`.claude/reviews/F-203-sliceC2b-pass-3.md` and the section "Lead rulings
after slice C2b review pass 3" of `.claude/plans/F-203-design.md`. This is a
review only and nothing was fixed. Every mutation was applied in place, run
and restored with `git checkout`. `git status` shows only this file beside
the untracked `.venv` and `node_modules` that were already there, and no
`target/` was left inside the worktree.

## Part (a), the pass 3 findings

| Finding | State | Evidence |
|---|---|---|
| D1, the shared attach path | Closed | `attach_with_context` registers through `register_volume_row` only under `#[cfg(feature = "volume-worker")]` (`canvas.rs:542`). Every other build runs `#[cfg(not(feature = "volume-worker"))]` plain `register` over `placeholder_views` and `stack_pass` (`canvas.rs:551`, `:589`, `:628`), which read the same as the sprint tip's `canvas.rs:273-286`. `DeviceState` and `Recovered` are imported only beside the volume build (`canvas.rs:20`). wasm32 `cargo check` exits 0 with no `ocelli-wasm` warning for the default, decode, video (with the unstable-apis cfg), mpeg2 (the same) and volume feature lines. The only warnings are in vendored `ritk-codecs` and `openjph-core`. |
| D2, the wasm32 clippy lines | Closed | All three wasm32 `--no-deps` clippy lines in the `wasm` arm (`bin/ocelli.sh:462-476`), run exactly as written, exit 0. `gate wasm` also passes them in sequence before it stops, see D1 below. |
| S1, the ignored GPU rows | Closed in the gate, see S2 for the record | The `gpu` arm only appends `cargo test -p ocelli-wasm --no-default-features --features volume-worker --lib -- --ignored --test-threads=1` after the oracle line and removes nothing (`bin/ocelli.sh:666-677`). `bin/ocelli.sh gate gpu`, run alone, is ALL GREEN. ocelli-render's ignored set passes, `gpu_candidate` passes 1, and the volume module's 5 ignored rows pass on a real adapter. No row printed the tier C skip line. `python3 scripts/guard_census.py` exits 0 with 0 watched by nothing. The census scans refusals and the `gpu` arm has none, so it neither confirms nor contradicts the gate's coverage. |
| S2, the dirt half of `tick_presented` | Closed | `a_submitted_tick_that_drew_only_the_other_row_presents_nothing_here` registers two rows and uploads one. Replacing `graph.dirty(id).is_ok_and(...)` with `true` turned it red, and only it. |
| S3, the stack positions | Closed | Construct refuses `StackPositions` (code 43) unless the positions are `0..dims[2]` once each (`volume.rs:960-972`). `TooManyFrames` is no longer swallowed (`volume.rs:1080`). With the duplicate guard and the gap check both removed, `a_duplicate_stack_position_refuses_the_construct_by_name` turned red. Removing either one alone stays green. Each covers the other because the instance count equals `dims[2]`, so by pigeonhole a duplicate implies a gap. The out-of-range fixture is refused by the `get_mut` `None` arm, which both mutations leave in place. |
| S4, a GPU row with no plane | Closed for register and the first draw, see S1 | `gpu_binding_ready` now answers `state.stored.is_none() \|\| state.stored_uploaded` for a stack pass (`graph.rs:5271`). `upload_stored_present`, the only writer of the stored texture, sets the flag (`graph.rs:3289`). `show_ortho` goes through it. Mutating the stack arm back to `true` (M1) turned the host row `a_stored_row_with_no_upload_is_not_scheduled_for_the_lut_pass` red, and also the GPU row `a_plane_less_row_is_never_drawn_and_its_cell_stays_black`. `acquire_dirty_surfaces` filters through `viewport_encodable` (`graph.rs:4976`), which reads the same decision, so a plane-less surface is never acquired or presented. |
| N1 | Partly closed, see N2 | A second extreme (254) now pins both ends of each route's set. |
| N2 | Closed | `tier_c_resize_steps` runs the worker's resize before the bitmap clear, and the host test pins the order. |
| N3 | Closed | `rebind_steps` is the seam and `volume_rebind_surface` consumes it in order. Swapping Configure and Bind (M4) turned `the_reattach_driver_configures_then_binds_then_rebinds_stored` red. |
| N4 | Closed | The stray `///` is gone (`volume.rs:3262`). |

### The render graph change, read against its contracts

- **Callers.** `crates/ocelli-render/src/graph.rs` is shared by every
  route. Every other `register_stored` caller is in ocelli-render's own
  tests, in `tier_b.rs` and in `ocelli-wasm/src/volume.rs`. No route
  outside the volume module ticks a stored row before its upload.
- **Caller-view rows.** `register` and `rebind` rows keep `stored` as
  `None`, so they stay ready and the render worker's stack path is
  unchanged.
- **Other pass kinds.** The ray, slab and overlay arms are unchanged.
- **Consumers of the outcome.** `FrameOutcome::Unavailable` was already
  answered for a missing ray, slab or labelmap binding. A plane-less stored
  row now joins that set. No consumer outside ocelli-render treats
  `Unavailable` as a capability refusal. `gpu_candidate` matches
  `Submitted`, and the volume glue reads it through `tick_presented` as not
  presented, with no event.
- **The gate.** All 140 of ocelli-render's ignored rows pass under
  `gate gpu`, so no existing GPU row depended on a stored row drawing
  before its upload.

## Part (b), new findings

### Defects

**D1. `scripts/pin_and_size_check.py:728-791`, `VOLUME_EXPORTS`. `gate wasm` is red on "volume bindings export setCpuInterpolation, which the volume module does not declare", apart from the expected absent size record.**
- **Where it comes from.** `setCpuInterpolation` is `canvas.rs:1180`,
  added by F-246 slice B (`aba3b4ec`). It reached this branch through the
  merge `bca57abc`, after `VOLUME_EXPORTS` was written in `1870e5bf`.
- **Why the siblings pass.** They are not kept out by a cfg. `bindCpuCanvas`,
  `resizeCpuCanvas`, `publishCpuCanvas`, `publishCpuColor` and
  `publishCpuInteraction` carry no cfg at all (`canvas.rs:1105-1246`). They
  pass because `VOLUME_EXPORTS` declares them under "The canvas exports
  render-worker implies". `setCpuInterpolation` sits in the same
  unconditional block under the same `render-worker` module cfg
  (`lib.rs:42`), so it is the same category.
- **The volume worker does not drive it.**
  - The plan names no CPU interpolation for MPR. Its tier C row
    (`F-203-design.md:1010`) draws through `present_cpu_plane` into the
    cell's own table slot, and records `bindCpuCanvas` and
    `publishCpuCanvas` as unused.
  - A linear raster is refused as `SecondInterpolant` (code 40) before the
    image is read.
  - The volume module's per-cell raster is its own slot's, not the
    session's that `setCpuInterpolation` sets.
  - Its only caller is `examples/folder-viewer/src/render-worker.js`.
- **The right fix.** Declare `setCpuInterpolation` in `VOLUME_EXPORTS`
  beside its siblings, with the same comment. A cfg on this one export
  would leave the volume module's surface inconsistent, because five
  siblings the volume worker also does not drive stay in. It would also
  edit F-246's code. Removing the whole unused CPU-canvas group from the
  volume build is a separate size question and needs its own ruling.
- **The other modules.**
  - The decode module does not compile `canvas` at all. `pkg-decode`'s
    d.ts has no `setCpuInterpolation`, and its check is a presence list
    plus `DECODE_ABSENT`.
  - `pkg-video` and `pkg-mpeg2` carry the export, which is correct
    because they are full render sessions. `check_video_exports` checks
    presence only, with no exact-set refusal, so they are not affected.
  - The render module has no exact-set check either.
  - So `VOLUME_EXPORTS` is the only list this leak breaks. Any future
    unconditional `render-worker` canvas export will break it the same way
    at the next merge.

### Smells

**S1. `graph.rs:2717` and `:4789`. The S4 ruling's "after `rebind_stored` and after recovery" half is watched by nothing.**
- Deleting both `state.stored_uploaded = false` resets, in `rebind_stored`
  and in `install_recovered`, left every row green. That covers
  `cargo test -p ocelli-render -- --ignored --test-threads=1` and all 5 of
  the volume module's ignored rows.
- With both resets gone, a row that drew before a loss keeps
  `stored_uploaded` true over its recreated zero texture. A re-shown cell
  whose `show_ortho` then refuses would be drawn through the neutral window
  over zeros, and that is the white pass 3 S4 named.
- The host test sets the flag by hand on a `Registry`
  (`graph.rs:6365-6440`). It pins `gpu_binding_ready`, not the resets.
- **Fix.** In a GPU row, upload, `rebind_stored`, tick and assert
  `Unavailable` for that row. Then do the same through `install_recovered`,
  or name the existing recovery row that can carry the assertion.

**S2. `bin/ocelli.sh:93` and `.claude/WORKFLOW.md:191-195`. The gate's description was not updated with its new selection.**
- The `--list` row still reads "native renderer ignored tests and tier A
  oracle candidate proof (D-04)". Pass 3's S1 fix asked for "its `--list`
  text".
- WORKFLOW.md still describes `gpu` as two selections, "Both selections
  run serially". The ruling says "the runbook records it".
- No runbook or LLD names the third selection. The census is silent on it
  by construction, so the census is not the record.
- **Fix.** Name the volume module's ignored rows in the `--list` row and in
  WORKFLOW.md's paragraph.

### Nitpicks

**N1. `volume.rs:8112-8117`. The plane-less GPU row asserts `[0, 0, 0, 0]` and calls it "the render graph's black clear".**
- The graph clears to `wgpu::Color::BLACK` (`graph.rs:5388`), which has
  alpha 1. Bytes with alpha 0 are the zero-initialised target that no pass
  ever touched.
- On the page, a plane-less surface is never acquired or presented, so the
  cell shows its canvas's transparent initial bitmap and whatever lies
  behind it, not an opaque black clear.
- The assertion is the right evidence that nothing drew. Its message and
  the ruling's wording name a different thing. A clear-only pass, which
  would satisfy the ruling's words, would turn the row red.
- **Fix.** Reword the message, or have the lead confirm which of the two
  the ruling means.

**N2. `volume.rs:384`, `:994` and `:7476-7486`. `residency.sampled` is `series_sample(dims[2])`, the list of positions.**
- Asserting it equal to `series_sample(17)` is the same call twice, so it
  says nothing about which slices were pooled.
- The helper's doc, "never recomputed beside the window it explains",
  overstates it.
- The evidence for the set is still the two-extreme windows. A mutation
  that drops an interior non-extreme slice would still survive.

**N3. `volume.rs:1080-1084`. A `TooManyFrames` from the pool refuses as `VolumeRefusal::Decode`.**
- It is unreachable after the permutation check.
- If it were reached, it would name a decode failure for what is a sample
  set fault. `StackPositions` is the honest name.

**N4. `graph.rs:303` and `:4826`. The docs for `FrameOutcome::Unavailable` and `tick` still say "no compiled pipeline".**
- A plane-less stored row now also answers `Unavailable` and keeps its
  dirt, as a missing ray, slab or labelmap binding already did.
- This is a public enum in a crate every route shares. One clause naming
  "or its bindings are not ready" would make the doc match the code.

## Verified clean

- **D1's builds.** wasm32 `cargo check -p ocelli-wasm` exits 0 for:
  - the default build
  - `--no-default-features --features decode-worker`
  - `--features video-worker` and `--features mpeg2-worker`, each under
    `CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS="--cfg web_sys_unstable_apis"`
  - `--features volume-worker`

  None of them prints an `ocelli-wasm` warning.
- **The render worker's stack path** uses plain `register` with
  `StoredRoute::PreApplied` over the 1 by 1 placeholders, the same as the
  sprint tip.
- **Mutations run by this pass.**
  - M1, the stack arm back to `true`: red, in the host row and the GPU row.
  - M3, both permutation guards removed: the duplicate fixture went red.
    Each guard removed alone stayed green, by pigeonhole.
  - M4, the rebind steps swapped: red.
  - The S2 dirt read set to `true`: red.
  - Both flag resets removed: green, which is S1.
- **No `unsafe`** in the diff. No pixel getter in `pkg-volume`'s d.ts.
- **Size headroom, for the lead.** `gate wasm` printed the video module at
  3,090,195 bytes against a 3,090,962 ceiling, 767 bytes of headroom.
  The ocelli-render change compiles into every module that links the
  renderer. This pass did not attribute the video module's growth against
  the sprint tip.
- **Commands**, all with
  `CARGO_TARGET_DIR=/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/target-f203c-rev`.

  | Command | Result |
  |---|---|
  | `cargo test -p ocelli-wasm --no-default-features --features volume-worker` | 130 lib (5 ignored) plus 5 and 4 pass |
  | the same with `decode-worker` | 20, 23, 2 and 8 pass |
  | both host clippy lines with `--all-targets -- -D warnings` | exit 0, only the vendored `ritk-codecs` warnings |
  | the five wasm32 `cargo check` lines | exit 0, no `ocelli-wasm` warning |
  | the three wasm32 `--no-deps` clippy lines | exit 0 |
  | `cargo test -p ocelli-wasm` | 69 plus 5 and 4 pass |
  | `cargo test -p ocelli-render` | 285 pass, 140 ignored |
  | `cargo test -p ocelli-pixel` | 200 pass |
  | `cargo test -p ocelli-folder-viewer --test remote_route` | 5 pass |
  | `cargo fmt --all --check` | clean |
  | `bin/ocelli.sh gate gpu`, alone | ALL GREEN |
  | `bin/ocelli.sh gate wasm` | all five packs built, all three wasm32 clippy lines clean, then `pin_and_size_check.py --with-size` fails on two items: the absent `ci/wasm-volume-size.json`, which is expected until integration, and D1 |
  | `python3 scripts/guard_census.py` | exit 0, 0 watched by nothing |
  | `bin/ocelli.sh gate guards` | ALL GREEN |
  | `bin/ocelli.sh gate docs` | ALL GREEN |
  | `python3 scripts/prose_check.py` | clean over 2111 files |

F-203 slice C2b, pass 4: 1 defect, 2 smells, 4 nitpicks. Not clean.
- **The pass 3 findings.** All are closed. D1 and D2 are closed in every
  wasm32 build and lint, and S1 is in `gate gpu`, which is green alone.
- **`gate wasm`** still fails on `setCpuInterpolation`, which
  `VOLUME_EXPORTS` must declare beside its CPU canvas siblings.
- **The S4 resets** after `rebind_stored` and after recovery are watched by
  nothing.
- **The gpu gate's `--list` row and WORKFLOW.md** still describe two
  selections.
