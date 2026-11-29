# F-203 slices C1 and C2a closing pass, and slice C2b pass 1

Reviewed HEAD 1870e5bf in `ocelli-wt/f203c` against
`.claude/reviews/F-203-sliceC1-pass-6-and-C2a-pass-4.md` and the plan
ranges the brief names in `.claude/plans/F-203-design.md`. This is a review
only and nothing was fixed. Every mutation was applied in place, run and
restored with `git checkout`. One temporary test file was written under
`crates/ocelli-pixel/tests/`, run once and deleted. No `--accept` flag ran
against the real tree. `git status` shows only this file beside the
untracked `.venv` and `node_modules` that were already there.

## Part (a), the pass 6 and pass 4 findings

| Finding | State | Evidence |
|---|---|---|
| C2a S1, the multi-victim removal order | Closed | `one_construct_evicts_exactly_the_two_least_recently_used_residencies` (`volume.rs:5208`) places series 32 after the two victims. MD, `sort_by_key(\|&(position, ..)\| position)` at `volume.rs:1068`, turned it red: "the second least recently used residency was evicted", left `(2, [1])`, right `(0, [])`. 116 others passed. |
| C1 S1, `expect_absent` watched by nothing | Closed | Property 11 (`guard_probe.py:544-570`). With line 380 changed to `if False and ...`, `--self-test` failed: "expect_absent is watched: run_probe returned 'pass'". The clean tree prints 11 properties. |
| C1 N1, the volume and video accept probes | Closed | Both declare `expect_absent="re-baselined"` (`catalogue.py:11402`, `:11415`). I reverted each write gate in turn to `and not path_problems:` (`pin_and_size_check.py:1554`, `:1558`). Each probe went red as a HARNESS failure naming 're-baselined'. The mpeg2 gate at `:1556` also went red through its own probe. |
| C1 N2, the mpeg2 success path | Closed | `pin_and_size_check.py:1328` is `problems.extend(bindings)` and nothing recomputes it. |

The fix commit adds nothing else to C1 or C2a. The C2a code beyond
`evict_for` is unchanged apart from the C2b additions reviewed below.

## Part (b), slice C2b

### Defect

**D1. `crates/ocelli-wasm/src/volume.rs:845`. The volume route's automatic window ignores Pixel Padding Value, so a padded CT series windows differently in MPR than in the stack view of the same series.** This is the brief's departure 6, and it is a defect.
- **What the routes do.** The volume route calls
  `pool.add_frame(&stored, &series_modality, None)`. The local stack route
  passes each frame's own padding in both of its automatic windows:
  - `preview.rs:1563-1572`, which reads `stored_padding` and passes it to
    `auto_window_frame` at `:1667-1672`.
  - `series_window.rs:372`, where `fold` passes `*padding` to
    `add_frame`.

  PS3.3 C.7.5.1.1.2 says padding is not image data, and
  `auto_window.rs:5-10` states that the pool leaves the frame's padding
  out.
- **Measured** with a temporary pool test, since deleted. The frame was
  stored 1 to 80 plus 20 samples of padding 63536, slope 1 and intercept
  -1024.
  - With `None`, the volume route's call, the window is centre 30744.47
    and width 63534.94.
  - With the padding range, the stack route's call, it is centre -983.5
    and width 79.0.

  The 1st and 99th percentiles land on the padding as soon as it fills
  more than 1% of the samples. A circular CT field of view fills about
  20%. So the MPR cell draws the body near black while the stack cell of
  the same series draws it at contrast. Every pixel is quietly different,
  and no test notices, because no volume fixture carries (0028,0120).
- **The brief's premise about F-202 does not hold.** F-202's remote route
  also passes `None` (`remote.rs:1073`, `auto_window(&staged.stored_scratch,
  &transform, None)`). Only the local route excludes padding. That is the
  same gap on the remote stack route, outside this slice, and the lead
  should rule on it separately.
- **What extraction the fix needs.** The padding reader that turns
  (0028,0120) and (0028,0121) into a `StoredRange` lives only in the
  native viewer:
  - `stored_padding` (`examples/folder-viewer/src/value.rs:158-178`), with
    its refusal above 24 stored bits.
  - `stored_range` and `exact_bound` (`preview.rs:1602-1640`).

  `ocelli_dicom::read_padding` is already shared, so the fix is:
  - Move the conversion into a shared crate as one function, for example
    in `ocelli-pixel` beside `StoredRange` or in `ocelli-dicom` beside
    `read_padding`, returning `Result<Option<StoredRange>, _>`.
  - Have `value.rs` and `preview.rs` call it.
  - In `construct`, project each sampled slice's metadata in pass 2, not
    only sorted slice 0's, and pass that slice's own range to `add_frame`.
    The stack route reads padding per frame.
  - Add a worker-path fixture over staged bytes carrying Pixel Padding
    Value, with the hand-computed window, under AC7.
- **Order note, for the same fix.** `series_sample` picks indices from
  the order it is given. The volume route samples in projected-IPP order.
  The stack route samples in the page's image order (`series_window.rs:283`).
  For more than 16 slices, two different orders can pick different slices
  and pool different samples. I did not measure the page's order. The
  fixture for this fix should pin it.

**D2. `crates/ocelli-wasm/src/volume.rs:2874-2898` and `:1250`. `resizeVolumeCanvas` neither resizes nor reconfigures a GPU cell, so on tiers A and B the bitmap stays at its first extent and CSS stretches it. That is AC24's named rejected implementation.**
- **What the code does.** For a non-C tier, `resize_volume_canvas` skips
  `canvas.set_width` and `set_height`. It calls `resize_cell`, which only
  records the box and returns at `:1250` (`None => return Ok(())`). Then
  it returns 1.
- **What it does not do.** It never calls `resizeOffscreenCanvas` or
  `RenderGraph::reconfigure_surface`, and it never ticks. Its own doc says
  "tiers A and B reconfigure through the canvas table". The plan routes a
  GPU resize to `resizeOffscreenCanvas` (`canvas.rs:98-114`, plan lines
  914-917 and AC24).
- **Why no test catches it.** The resize host test
  (`volume.rs:6564`) binds tier C only.
- **Fix.** On the GPU path, call `crate::canvas::resize_offscreen_canvas`
  with the passed canvas and the same four numbers, then tick through
  `with_volume_graph` so the held plane redraws at the new extent. Push
  presented after a successful tick.

**D3. `crates/ocelli-wasm/src/canvas.rs:249-259` and `volume.rs:2908-2948`, `:3098-3115`. The recovery driver discards `Recovered` and never installs it, so every re-show draws with pipelines and bind groups the dead device owned.**
- **What the code does.** `volume_recover_device` returns
  `rebuilt.map(\|_\| ())`.
- **What the contract requires.** `GpuContext::recover` states "The
  caller reinstalls the pipelines" (`gpu.rs:461`).
  `RenderGraph::install_recovered` (`graph.rs:4704`) is that call. It also
  drops every surface, which "the shell ... supplies ... again through
  `bind_surface`" (`graph.rs:4740-4742`).
- **What the driver does instead.** `reshow_gpu` goes straight to
  `reconfigure_surface`, `set_voi`, `show_ortho` and `tick` on the
  uninstalled graph. On a real loss, the old uniform buffers and pipelines
  meet the new device, so the re-show fails or raises a wgpu validation
  error.
- **What the plan asks for.** AC22 says the driver "re-attaches the
  surfaces and re-shows the list's planes". The worker keeps no
  OffscreenCanvas for a GPU cell, because `attach_offscreen_canvas`
  consumes it, so it cannot re-attach either.
- **Severity.** This is open evidence on a real device. But the code
  contradicts the pinned API's documented sequence, and CLAUDE.md asks
  that GPU code be checked against the pinned crate rather than trusted.
- **Fix.**
  - Have `volume_recover_device` return the `Recovered`, and call
    `graph.install_recovered(&context, &recovered)` before the context
    goes back into the table.
  - Retain each GPU cell's canvas, or have the message layer resend it,
    so the driver can rebind the surface before `reshow_gpu`.

**D4. `crates/ocelli-wasm/src/volume.rs:3071-3072` and `:3092`. On tiers A and B, every named ortho refusal is flattened to `Graph`, code 42, "graph-refused". So AC12's oversize refusal is never named on the only tiers where it can happen, and AC12's worker-half host test does not exist.**
- **The flattening.** `show_plane` maps the `OrthoError` to its
  `VolumeRefusal` and then calls `.name().to_owned()`, inside a closure
  whose `Err` is wrapped by `.map_err(VolumeRefusal::Graph)`. So the codes
  never reach the ring:
  - `OversizePlane`, code 38.
  - `SecondInterpolant`, code 40.
  - `PlaneIncomplete`, code 37.

  The ring carries 42 and the reply names "graph-refused". A loss during
  a window change refuses the same way, because `window_draw` has no
  `DeviceLost` check, so the cell gets 42 and not 32.
- **Where code 38 can still arise.** Only through `present_cpu_slot`
  (`:2068`). Tier C never uploads, so that path cannot produce it.
- **The missing test.** AC12 asks for a volume.rs host test that, given
  the refusal value, the status reply names it, a refused event is
  pushed, and the held plane is unchanged. `grep OversizePlane` finds only
  the code table and the two mappers.
- **A second issue in the mapping.** `OrthoError::Upload(_)` is mapped to
  `OversizePlane` whatever the `UploadError` is. Only `ExtentUnavailable`
  is the oversize case (`graph.rs:511-512`).
- **Fix.**
  - Make the `with_volume_graph` closure return `VolumeRefusal`, or carry
    the mapped refusal out, so the ring code is the named one.
  - Map `Upload(ExtentUnavailable)` alone to `OversizePlane`.
  - Check `device_lost()` in `window_draw` on a GPU cell.
  - Add the AC12 worker-half host test over a seam that answers the
    refusal value.

### Smell

**S1. `crates/ocelli-wasm/src/volume.rs:1655-1660` and `:2761`. A probe refusal is answered by nothing.** This is departure 4.
- **What the code does.** The probe lands no ring event, which needs a
  ruling (see departure 4). And `volume_probe` returns an empty
  `Vec<u8>` for every refusal: `UnknownResidency`, `NoCell`,
  `WrongResidency` and `NoSample`.
- **Why that is a smell.** The doc says "the message layer answers by
  name", but the message layer gets no name, no code and no residency id.
  So the page cannot tell an out-of-grid or absent sample, where it
  should show no value, from a stale residency, where it should discard
  the reply. The plan wants every reply to carry the residency id
  (rewrite ruling 5).
- **Fix.** Return a fixed refusal record, for example the residency id at
  0..8 and the refusal code at 8..12 with a zero-length value marker, or
  prefix the 36-byte record with a status code. Then pin it in
  `the_probe_replies_the_modality_value_and_the_patient_point`.

### Nitpicks

**N1. `volume.rs:173-179`.** The `code()` doc still says "The later codes
keep their numbers, so the page's event vocabulary never shifts". The
level, brick and slab lump moved from 26 to 28 in this commit. No consumer
exists (see departure 3), so the sentence should say the plane-path
renumber happened before any page read the codes.

**N2. `volume.rs:884`.** `eprintln!("auto window failed")` goes to the
no-op stderr sink on `wasm32-unknown-unknown`. A failed pool then leaves
`initial_window` `None`, and every first draw refuses `window` with no
trace of why. Drop the print, or carry the `AutoWindowError` as a named
reason.

**N3. `volume.rs:2857-2859`.** On tiers A and B, `attachVolumeCanvas`
calls `attach_offscreen_canvas` before the worker's own guard in
`bind_gpu`. A double bind of a bound GPU cell therefore replaces the
canvas table's surface and only then refuses `Capacity`. AC23's ninth cell
is still refused before any bind, by `row_index` at `canvas.rs:83`. Call
`bind_gpu`'s checks first.

**N4. `volume.rs:1565`.** `window_draw` moves `cell.window` before
`re_present`. A raster or blit refusal from `re_present` then leaves the
new window beside the old drawn bytes, which contradicts the comment at
`:1554-1556` that a refused window keeps the last one. Move the
assignment after a successful present, or restore it on `Err`.

**N5. `volume.rs:1752`.** `reshow_entries` bumps `cell.generation`, but no
export returns it and no path compares it. The "stale against the
re-show" sentence (`:427-428`) describes nothing yet. Name it as slice D's,
or drop the field.

**N6. `canvas.rs:252-257`.** If the put-back borrow fails, the context and
the adapter are dropped silently, which loses the device for the session.
The table cannot be busy on one thread with no borrow across the await,
so this is unreachable today. A `debug_assert!` or a named error would
keep it that way.

## The six departures

1. **`volume_facts(viewport)` export.** Acceptable.
   - It is the plan's `facts` reply, copied out as a fixed 44-byte record
     in the `copy_state` pattern, the same shape as the probe.
   - The plan's surface sentence (lines 480-512) lists no facts export,
     but the page needs one to receive the post-pass facts.
   - `VOLUME_EXPORTS` pins it.
   - It needs a one-line lead ruling only to add it to the plan's
     enumerated surface.
2. **`attachVolumeCanvas`, `resizeVolumeCanvas`, `volumeRecover`.** The
   shape is acceptable, and the implementation is not.
   - Why new exports are needed: `attachOffscreenCanvas` cannot bind the
     worker's own cell table or its tier C slot. Plan lines 914-917 and
     AC22 describe behaviour, not an export name, so new wrappers are a
     reasonable reading.
   - They need a lead ruling to record them in the plan's surface.
   - As written, two of the three break their contract: D2 for resize and
     D3 for recovery.
3. **Refusal codes renumbered.** Acceptable, and no ruling is needed.
   - I grepped `examples/folder-viewer` and `packages/core` for each
     number and name, and for every volume export name. The only hits are
     unrelated MPEG-2, video and waveform codes, and no volume worker
     script exists yet.
   - Before this commit, 26 was a lump holding `PlaneOutOfRange`,
     `ObliquePlane` and the level, brick and slab errors. The plan
     enumerates no codes.
   - Slice D's page sentences must be written from this table. N1 is the
     stale comment.
4. **Probe refusals land no ring event.** This needs a lead ruling.
   - Plan lines 856-860 say "Every refusal above is answered by name in a
     status reply and lands on the ring as a refused event", and the
     probe is "above".
   - The reason given is sound: one probe per batched pointer move would
     flood a 256-event ring.
   - The ruling should also require the name channel the export lacks
     today (S1).
5. **The re-show list names every held cell, CPU cells included.**
   Acceptable, and no ruling is needed.
   - The tier resolves once (`canvas.rs:887-905`), so CPU cells and GPU
     cells never share a table.
   - On tier C, `volume_device_state` is `Live` and `recovery_action`
     answers `Live`, so the CPU entries are reachable only from host
     tests. They let those tests drive the list, and production never
     re-shows a CPU cell.
6. **Pixel Padding Value not fed to the automatic window.** This is a
   defect, D1, and no ruling can make it right. The MPR plane and the
   stack frame of one padded series draw at different windows. D1 states
   the extraction the fix needs. The brief's premise that F-202's remote
   route passes the padding is false (`remote.rs:1073` passes `None`).

## Verified clean

- **Geometry, recomputed from PS3.3 C.7.6.2.1.1, not from the code.** AC1
  voxel `(i, j, k)` sits at `(1.6i, 0.8j, 10k)`.
  - Sagittal at i = 2: display row `+y` and display column `-z`, which is
    `-viewUp`. Pixel `(c, r)` is voxel `(2, c, 2 - r)` at
    `(3.2, 0.8c, 20 - 10r)`. Pixel (1, 0) reads 212 at (3.2, 0.8, 20).
  - Coronal at j = 1: pixel `(c, r)` is voxel `(c, 1, 2 - r)`. Pixel
    (3, 0) reads 213 at (4.8, 0.8, 20).
  - AC8 meeting point: axial k = 1 pixel (2, 1), sagittal pixel (1, 1) and
    coronal pixel (2, 1) are all voxel (2, 1, 1). Stored 112 reads
    `2 * 112 - 1024` = -800 at (3.2, 0.8, 10). Stored 212 reads -600.
  - Fixture P: the normal is `(1,0,0) x (0,0,-1)` = `(0,1,0)`, and voxel
    `(i, j, k)` sits at `(1.6i, 10k, -0.8j)`.
    - Acquired at k = 1, pixel (2, 0) reads 102 at (3.2, 10, 0).
    - Patient sagittal pixel (2, 1) is voxel (2, 1, 2) = 212 at
      (3.2, 20, -0.8), with `column_mm` 10 and `row_mm` 0.8.
    - Patient axial at j = 1, pixel (2, 0) is voxel (2, 1, 0) = 12.
  - Every test assertion matches these values.
- **Edge letters, recomputed with the C.7.6.1.1.1 rule.** The rule is the
  same as `preview.rs:3220-3244`, ties included.

  | Plane | Left | Right | Top | Bottom |
  |---|---|---|---|---|
  | AC1 sagittal, row `(0,1,0)`, column `(0,0,-1)` | A | P | H | F |
  | AC1 coronal | R | L | H | F |
  | AC1 acquired | R | L | A | P |
  | Fixture P acquired | R | L | H | F |

  The sagittal aspect is 10 / 0.8 = 12.5.
- **Oblique 30 and 30.**
  - Rotating `(0,-1,0)` about `x` by 30 degrees gives
    `(0, -0.866025, -0.5)`.
  - Rodrigues with `u . v = 0` gives the row
    `(0.866025, 0, 0) + 0.5 (0, -0.5, 0.866025)` =
    `(0.866025, -0.25, 0.433013)`.
  - The half extents are 2.4 * 0.866 + 0.8 * 0.25 + 10 * 0.433 = 6.6086
    and 0.8 * 0.866 + 10 * 0.5 = 5.6928. That gives 19 columns and 17
    rows.
  - Pixel values, from 100k + 10j + i at the continuous index:

    | Pixel | Index (i, j, k) | Value |
    |---|---|---|
    | (9, 8) | (1.5, 1, 1) | 111.5 |
    | (10, 8) | (1.93301, 0.75, 1.034641) | 112.8971 |
    | (9, 9) | (1.5, 1.866025, 1.04) | 124.1603 |
- **Window bytes, PS3.3 C.11.2.1.2.1 and C.11.2.1.3.2.**

  | Window | Hand computation | Byte |
  |---|---|---|
  | -823 / 4 LINEAR at x = -823 | `((0.5) / 3 + 0.5) * 255` = 170.0 | 170, and 85 inverted |
  | -823 / 4 LINEAR_EXACT | 127.5 | 128 |
  | -900 / 400 at x = -801 | `(99.5 / 399 + 0.5) * 255` = 191.09 | 191, and 64 inverted |

  The 0-degree oblique's column 2 row 0 sits at index (0.5, 0, 1) and
  reads 100.5.
- **Once and only once.**
  - Modality is applied once on each path:
    - The probe applies it once (`:1698`).
    - Tier C applies it through the `Presentation`'s chain.
    - Tiers A and B pass the chain to `set_voi`, and the `PreApplied`
      upload applies it. The host never applies it.
  - Windowing happens once, in the chain.
  - Inversion happens once. The 1 x 1 pin reads 85, not 170.
  - The tier C window rebuild re-presents the held image. The
    `cell_sample_bits` before and after are identical, so nothing is
    re-resliced.
- **`as` casts and rounding.**
  - `index as u32` (`:1883`) runs after finite, non-negative, integral and
    `<= u32::MAX` checks, so it is exact.
  - `centre` and `width as f32` (`:1959`, `:1964`) are documented
    narrowings to the VOI domain.
  - `pixels.length() as usize` (`:2981`) is lossless on wasm32.
  - Bytes come only from `present_cpu_plane`'s `display_index`.
- **Mutations of C2b values, each restored.**

  | Mutation | Result |
  |---|---|
  | M1, probe replies the stored sample | 2 tests red |
  | M2, the right letter read from the column cosine | 4 red |
  | M3, the stale-presentation rebuild skipped | 2 red |
  | M4, `pixel_world` swapping column and row | 5 red |
- **Pixels never leave the worker.**
  - `crates/ocelli-wasm/pkg-volume/ocelli_wasm.d.ts` from
    `bin/ocelli.sh wasm-volume` declares 49 functions and no class.
  - `check_volume_exports()` against it returns no problems.
  - `previewCpuCanvasResize` occurs 0 times in the d.ts and the js.
  - `volume_probe` returns one f32 value and one f64 patient point in 36
    bytes, and `volume_facts` returns 44 bytes of facts.
  - The unit tests at `test_pin_and_size_check.py:995-1040` pin the exact
    set and the getter refusal.
  - `ci/wasm-volume-size.json` is still absent, which is the coordinator's
    accept at integration.
- **Commands**, all with
  `CARGO_TARGET_DIR=/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/target-f203c`.

  | Command | Result |
  |---|---|
  | `cargo test -p ocelli-wasm --no-default-features --features volume-worker` | 117 lib plus 5 pass |
  | the same with `decode-worker` | 20, 11, 2 and 8 pass |
  | both clippy lines with `--all-targets -- -D warnings` | exit 0, only the vendored `ritk-codecs` warnings |
  | `cargo test -p ocelli-wasm` | 69 plus 5 pass |
  | `cargo test -p ocelli-render` | all pass, adapter rows ignored |
  | `cargo test -p ocelli-volume` | all pass |
  | volume-worker wasm32 `cargo check` | exit 0, vendored warnings only |
  | `bin/ocelli.sh wasm-volume` | built |
  | `cargo fmt --all --check` | clean |
  | `python3 -m unittest scripts/tests/test_pin_and_size_check.py` | 93 pass |
  | `python3 scripts/guard_probe.py --self-test` | OK, 11 properties |
  | `python3 scripts/guard_census.py` | exit 0, 0 watched by nothing |
  | `bin/ocelli.sh gate guards` | ALL GREEN |
  | `bin/ocelli.sh gate docs` | ALL GREEN |
  | `python3 scripts/prose_check.py` | clean over 2062 files |

F-203 slices C1 and C2a, closing pass: 0 defects, 0 smells, 0 nitpicks.

Verdict, slices C1 and C2a: clean. All four findings are closed, and each
mutation the brief named goes red.

F-203 slice C2b, pass 1: 4 defects, 1 smell, 6 nitpicks.

Verdict, slice C2b: not clean.
- **The host geometry, values, letters and tier C window path are right.**
  I recomputed them from the standard.
- **The defects.**
  - The volume route's automatic window counts padding the stack route
    leaves out, which is a quietly different pixel.
  - On tiers A and B, the resize leaves the bitmap at its first extent.
  - The recovery driver draws on an uninstalled graph.
  - The named ortho refusals collapse to code 42.
- **Rulings needed.** Departures 1, 2 and 4 each need a lead ruling to
  record them in the plan.
