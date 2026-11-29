F-203 slice C2b, pass 2: 3 defects, 3 smells, 3 nitpicks.

Verdict: not clean.

Reviewed HEAD bf1dd36f in `ocelli-wt/f203c` against
`.claude/reviews/F-203-sliceC2b-pass-1.md` and the section "Lead rulings
after slice C2b review pass 1" of `.claude/plans/F-203-design.md`. This is a
review only and nothing was fixed. Every mutation was applied in place, run
and restored with `git checkout`. No `--accept` flag ran. `git status` shows
only this file beside the untracked `.venv` and `node_modules` that were
already there, and no `target/` was left inside the worktree.

## Part (a), the pass 1 findings

| Finding | State | Evidence |
|---|---|---|
| D1, padding-aware automatic window | Closed, with S2 and S3 below | The volume route calls `decode_support::padding_stored_range` per sampled slice and passes the range to `add_frame` (`volume.rs:900-913`). Mutating the call to pass `None` turned `the_volume_automatic_window_reads_the_padding_range` red, and 120 others passed. |
| D2, GPU resize | Closed as asked, see S1 | The GPU branch calls `resize_offscreen_canvas`, which reconfigures the bound surface (`canvas.rs:100-145`), records the box, then ticks. Mutating `resize_cell` to drop height and dpr turned 2 tests red. |
| D3, recovery install and re-attach | Partly closed, see D1 and D2 below | `volume_install_recovered` now runs first, and `recovery_steps` orders install, re-attach, re-show. Moving the re-attaches after the re-shows turned 1 test red, and moving the install last turned it red as well. But the re-attach it adds breaks two contracts of the pinned graph. |
| D4, named ortho refusals | Closed | `with_volume_graph` now carries `VolumeRefusal`, `map_ortho` maps `Upload(ExtentUnavailable)` alone to `OversizePlane`, and `set_window` checks `device_lost()` first. Mapping `ExtentUnavailable` to `Graph` turned 1 test red. Mapping `SecondInterpolant` to `Graph` turned 2 red. |
| S1, named probe refusal | Closed | The refusal record is 32 bytes: the handle at 0..8, the code at 8..12 and the NUL-padded name at 12..32. The test pins `no-sample` (36), `wrong-residency` (31) and `unknown-residency` (30) beside the 36-byte value record. Writing a zero residency turned 1 test red. Writing a zero code turned 2 red. |
| N1 to N6 | Closed | N1 is the reworded `code()` doc. N2 is the dropped print. N3 is `ensure_gpu_bindable` before `attach_offscreen_canvas` (`volume.rs:3067`). N4 is `restore_cell_window` on both refusal arms. N5 is the generation doc naming slice D. N6 is the named put-back error. |

## Part (b), new findings

### Defects

**D1. `crates/ocelli-wasm/src/canvas.rs:486` and `volume.rs` `show_plane`. On tiers A and B every volume plane draw refuses, because the canvas-table row has no stored texture. The recovery re-attach then refuses too, once that is fixed.** Pass 1 missed this, and it predates this fix round.
- **The registration.** `attach_with_context` registers each row with
  `RenderGraph::register` (`graph.rs:2136`). That call creates no stored
  texture, and the registry state starts at `stored: None`
  (`graph.rs:1429`).
- **The upload.** `show_ortho` uploads through `upload_stored_present`.
  Its first line is `self.remembered(id)?` (`graph.rs:3230`), which
  answers `UploadError::NotStored` for a viewport with no stored extent
  (`graph.rs:3444`). Every `ortho.rs` GPU test registers with
  `register_stored` (`tests/ortho.rs:371` and on). No path in
  `crates/ocelli-wasm` calls `register_stored` or `upload_stored`.
- **The effect.** Each tier A and B `volume_plane` goes to `Graph` (42)
  with the not-stored text, and no MPR cell ever draws on a GPU tier.
  `map_ortho` now names it correctly, but the draw it names cannot happen.
- **What this does to the D3 fix.** Once rows are registered with
  `register_stored`, `volume_rebind_surface`'s `graph.rebind` returns
  `GraphError::StoredNeedsRebind` for every viewport that owns a stored
  texture (`graph.rs:2578-2580`, pinned by `tests/surface.rs:291`). The
  re-attach would then fail on the first GPU cell that ever drew, which
  is the case recovery exists for.
- **Fix.**
  - Register volume rows through `register_stored` at the cell's extent.
  - Recreate the slot after `install_recovered` with `rebind_stored`,
    not `rebind`.
  - In the same change, re-read the plan's AC22 sentence that
    `rebind_stored` leaves the caller to upload again. `reshow_gpu`'s
    `show_ortho` is that upload.

**D2. `crates/ocelli-wasm/src/canvas.rs:332-366`. The recovery re-attach binds a surface it never configures. The first re-show's tick then acquires a texture from every other re-attached surface, and a GPU cell with no held plane is never configured at all.**
- **The contract.** `bind_surface` (`graph.rs:2446-2448`) says "The
  caller configures `surface` before this, at `extent`. `tick` calls
  `get_current_texture`, which panics on a surface that was never
  configured." `attach_with_context` calls `configure_viewport` before
  `bind_surface` (`canvas.rs:459-461`). `volume_rebind_surface` goes from
  `attach_target` straight to `bind_surface`.
- **The sequence.** `recovery_steps` re-attaches every GPU cell before
  any re-show. Each re-attached viewport is then bound, holds a slot from
  `rebind`, and is `Dirty::full()` from `install_recovered`. The first
  `Reshow` reconfigures only its own surface, and then `graph.tick`
  encodes every dirty viewport. So with two GPU cells, the first re-show's
  tick acquires from the second, unconfigured surface.
- **Cells outside the list.** A bound GPU cell that holds no plane is
  re-attached but is not in `reshow_entries`. Nothing ever configures it,
  and the next tick by any cell reaches it.
- **Why no test sees it.** The host test pins only the step order of a
  pure list. D1 currently stops the re-show before its tick.
- **Fix.** Call `context.configure_viewport(&surface, adapter, extent)`
  before `bind_surface` in `volume_rebind_surface`, as
  `attach_with_context` does.

**D3. `crates/ocelli-wasm/src/volume.rs:3104-3114` and `:3270`. A tier C resize to a new extent always fails at the blit, and the canvas is left cleared. AC24's tier C row does not work in the browser.** This predates this fix round, which moved the branch without changing it.
- **What the code does.** `resize_volume_canvas` sets the canvas's width
  and height, which clears the bitmap. `resize_cell` re-presents at the
  new extent, so `cpu_bytes` has the new length. Then `blit` compares that
  length with `publication.pixels.length()`. `retain` sized that array
  once, at attach (`:3270` and on, called only from `:3061`), so the blit
  answers `Raster(Length)`.
- **The compiler already says so.** `bin/ocelli.sh wasm-volume` prints
  `warning: field 'extent' is never read` at `volume.rs:3027`. It is the
  one `ocelli-wasm` warning in the wasm32 build. The `Publication` records
  its extent and no resize ever reads it or rebuilds the image.
- **Why no test sees it.** The host resize test covers only the worker
  half.
- **Fix.** On a tier C resize, rebuild the publication's `ImageData` and
  `Uint8ClampedArray` at the new extent before the blit. The simplest way
  is to call `retain(viewport, &canvas, [extent.0, extent.1])` again.
  The `extent` field can then guard that rebuild.

### Smells

**S1. `volume.rs:3122-3130`, and `show_plane`, `set_window` and `reshow_gpu`. The presented event is pushed whatever the tick answered.**
- **What pass 1 asked for.** D2's fix said "push presented after a
  successful tick".
- **What the code does.** `graph.tick(ctx)` returns a `FrameOutcome`:
  `Submitted`, `Noop`, `DeviceLost` or `Unavailable` (`graph.rs:290-308`).
  Every call site drops it, then pushes presented. The resize pushes it
  even when the cell holds no plane, because it checks only that
  `cell_residency` is non-zero.
- **The consequence.** A loss between the `set_window` check and the
  tick, or a surface that yields no texture, puts a presented event on the
  ring for a frame that never drew. The comment at `:1726-1728` calls this
  "the plan's successful-tick rule", and nothing checks it.
- **Fix.** Return the outcome from the closure, and push only on
  `Submitted` with this viewport drawn. Refuse `DeviceLost` by name.

**S2. `volume.rs:3544-3547`, `:3656-3662` and `:900-913`. Two of the volume call site's arguments are watched by nothing.**
- **The fixture.** It plants one unsigned padding value, 4095, and no
  test sets `padding_limit`.
- **The signed argument.** Inverting the `Signed` comparison at the call
  site left all 121 tests green. Reinterpreting 4095 as `i16` changes
  nothing.
- **What does watch the reader.** The shared reader's own refusals are
  watched by the remote suite. Dropping the stored-bit bound turned
  `a_padding_range_above_the_stored_bit_bound_refuses_only_the_automatic_window`
  red, while the volume suite stayed green. So the volume route's own
  arguments rest on no test.
- **Fix.** Add one volume fixture that would go red for a wrong signed
  flag or a dropped limit. For example, a padding value of 63536 (US) on
  unsigned data, or SS -2000 with a limit on signed data, with a hand
  window.

**S3. `volume.rs:844-846` and `examples/folder-viewer/src/page.html:5401`. For a series of more than 16 slices, the MPR window and the stack window pool different slices. The ruling's claim "windows identically" is unproven there.**
- **The two orders.** The page sorts a series by Instance Number and
  posts that order to `/series-window`. The volume route samples
  `series_sample` over the projected-IPP order.
- **Why they differ.** `series_sample` is not symmetric under reversal.
  For 20 slices it picks 0, 1, 2, 3, 5, 6, 7, 8, 10, 11, 12, 13, 15, 16,
  17 and 19. Reversed, that set is 0, 2, 3, 4, 6, 7, 8, 9, 11, 12, 13,
  14, 16, 17, 18 and 19.
- **The common case.** An axial CT whose Instance Number runs head to
  feet is in the reverse of ascending IPP along the normal. In that case
  the two routes pool different slices and can draw different windows.
- **What was asked and what was done.** Pass 1's order note asked the
  fixture to pin this. The fixture uses 3 slices and says in its comment
  that both orders then agree, which avoids the question.
- **Fix.** This needs a lead ruling. Either sample the volume route in
  Instance Number order, the page's order, or record the divergence and
  restrict the ruling's sentence to series of at most 16 slices.

### Nitpicks

**N1. `volume.rs:1802-1804`.** The `probe` doc still says "A probe refusal
answers by name in the status reply". It now answers in the probe's own
32-byte record, as `volume_probe`'s doc says.

**N2. `volume.rs:6742-6743`.** "A window computed over
the padding would count 106 values" should say 108: 100 counted values plus
2, 2 and 4 padding samples. The ranks it names are right for 108, at
`108.div_ceil(100) = 2` (1025) and `10692.div_ceil(100) = 107` (4095).

**N3. `volume.rs:3121-3122`.** The GPU resize calls `resize_offscreen_canvas`
before `worker.resize_cell`. So a worker refusal, such as `NoCell`, leaves
the canvas table's surface reconfigured. This is the N3 shape on the resize.
Run the worker's check first.

## Verified clean

- **The padding fixture's hand values, recomputed.**
  - The slices hold 34, 34 and 32 counted values: 1024 to 1121, plus two
    2048s. That is 100 values, beside 8 padding samples of 4095.
  - Each frame is 36 samples and `sample_budget(3)` is 349,525, so the
    stride is 1.
  - The nearest-rank ranks over 100 are 1 and 99. Sorted, that gives 1024
    and 2048, the 99th and 100th values being the two 2048s.
  - `margin_pair` moves each 16 f32 units. The spacing in [1024, 2048) is
    2^-13, so 1024 + 16 * 2^-13 = 1024.001953125 and
    2048 - 16 * 2^-13 = 2047.998046875.
  - The width is 1023.99609375, which is exact in f32 at 2^-14 spacing.
    The literal `1023.9961_f32` rounds to the same f32, since the gap is
    6.25e-6, under half a unit.
  - The centre is 1024.001953125 + 511.998046875 = 1536.0.
  - LINEAR_EXACT, PS3.3 C.11.2.1.3.2, maps the moved pair to 0 and 255.
- **The remote route is unchanged in behaviour.**
  - `git diff HEAD~1 -- crates/ocelli-wasm/src/remote.rs` moves
    `padding_stored_range` and `EXACT_STORED_BITS` into `decode_support`
    in the same order: `read_padding`, then the i16-or-u16 bound, then
    the more-than-24-bits refusal.
  - No remote test changed, and the decode-worker suites and
    `remote_route` pass.
- **Padding semantics.**
  - Signed: `read_padding` reinterprets a US value as `i16` under Pixel
    Representation 1, and reads SS directly (`frame_open.rs:1449-1455`).
    `padding_bounds` tries `i16` first, so negative bounds are exact.
  - A limit below the value: it is refused as `PaddingOrder` for every
    photometric except MONOCHROME1, where it is required
    (`frame_open.rs:1155-1172`).
  - An accepted reversed pair: `padding_contains` orders it by min and
    max (`auto_window.rs:84-91`).
  - A refused range: it skips that slice on the volume route, the local
    fold's rule (`series_window.rs:335-372`).
- **The `any(test, wasm32)` gates.** `mod volume` itself compiles only
  under `all(feature = "volume-worker", any(test, target_arch = "wasm32"))`
  (`lib.rs:77`). So un-gating `bind_gpu_cell` and `gpu_extent` adds
  nothing to a native non-test build, and the ungated `ensure_gpu_bindable`
  and `cell_residency` are not in it either.
- **No `unsafe`** in the diff.
- **Pixels never leave the worker.** The probe answers 36 or 32 bytes.
  `pkg-volume/ocelli_wasm.d.ts` declares 49 functions and no class, and
  `previewCpuCanvasResize` is absent.
- **`ci/wasm-volume-size.json` is absent.**
- **Commands**, all with
  `CARGO_TARGET_DIR=/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/target-f203c-rev`.

  | Command | Result |
  |---|---|
  | `cargo test -p ocelli-wasm --no-default-features --features volume-worker` | 121 lib plus 5 and 4 pass |
  | the same with `decode-worker` | 20, 23, 2 and 8 pass |
  | both clippy lines with `--all-targets -- -D warnings` | exit 0, only the vendored `ritk-codecs` warnings |
  | `cargo test -p ocelli-wasm` | 69 plus 5 and 4 pass |
  | `cargo test -p ocelli-render` | all pass, adapter rows ignored |
  | `cargo test -p ocelli-folder-viewer --test remote_route` | 5 pass |
  | `cargo fmt --all --check` | clean |
  | `bin/ocelli.sh wasm-volume` | built, with one `ocelli-wasm` warning, D3 |
  | `python3 scripts/guard_census.py` | exit 0, 0 watched by nothing |
  | `bin/ocelli.sh gate guards` | ALL GREEN |
  | `bin/ocelli.sh gate docs` | ALL GREEN |
  | `python3 scripts/prose_check.py` | clean over 2109 files |

F-203 slice C2b, pass 2: 3 defects, 3 smells, 3 nitpicks. Not clean.
- **The pass 1 findings.** The padding window, the named refusals, the
  probe record and the six nitpicks are closed.
- **The GPU path.** The volume plane cannot upload on tiers A and B,
  because its row has no stored texture. The recovery re-attach skips the
  surface configure and uses the wrong rebind for a stored viewport.
- **The tier C resize** never rebuilds its publication.
- **A lead ruling is needed** on the sampling order, S3.
