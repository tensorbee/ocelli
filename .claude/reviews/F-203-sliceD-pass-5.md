F-203 slice D, pass 5: 2 defects, 2 smells, 2 nitpicks.

Verdict: not clean.

Reviewed HEAD 8a17aa5b (fix round 4) in `ocelli-wt/f203c` against `.claude/reviews/F-203-sliceD-pass-4.md` and "Lead rulings after slice D review pass 4" in `.claude/plans/F-203-design.md`. This is a review only and nothing was fixed. Every mutation was applied in place, run, and restored with `git checkout`, and `pkg-volume` was rebuilt after each Rust mutation and again after each restore. `git status` shows only this file beside the untracked `.venv`, `node_modules` and `tools/bench/node_modules` that were already there. The `target/f216-runs`, `target/f245-launcher-debug` and `target/doc` directories that `cargo test -p ocelli-folder-viewer`, `gate viewer-browser` and `gate docs` wrote at the worktree root were removed.

Browser evidence came from `mpr.mjs` and from three probes in the reviewer's own scratch directory (`rev-f203c-d5`): `probe.mjs`, a GPU bind on coronal followed by two resize rejections the vocabulary does not name and a read of the oblique angle controls, `probe2.mjs`, the same with a clean run and with a legitimate resize after the refusal, and `hold.mjs`, the S3 row's hold replayed with a count of every resize message the page posts. The fixture was pass 2's three synthetic series (`rev-f203c-d2/series`). Each viewer was stopped by the PID it printed.

## The round's fixes

- **Pass 4 D1, the resize refusals.**
  - `resize_volume_canvas`'s GPU arm now maps every canvas-table rejection to `VolumeRefusal::DeviceOpen` (`volume.rs:3775-3776`), and `runResize` maps any string the vocabulary does not name to `device-open` (`volume-worker.js:937-938`).
  - Driven in a browser on tier A: an oversize resize (20000 CSS px, the `ExtentUnavailable` arm of `configure_viewport`, `gpu.rs:370-373`) and a zero dpr (`device_extent`'s `NonPositiveRatio`) each answered `{"ok":false,"code":45,"name":"device-open"}`. The status line read "The volume route refused: device-open." both times, with no wgpu or canvas-table text.
  - The new vitest row is red without the worker guard, see Mutations. The name the resize borrows is S1.
- **Pass 4 D3, the export list.**
  - `VOLUME_EXPORTS` declares `volume_extents`, `volume_residency` and `volume_refusal_code` under the volume surface and `accept_presentation_mask` under the session surface, as ruled.
  - `python3 scripts/pin_and_size_check.py --with-size` now exits 1 with the single complaint that `ci/wasm-volume-size.json` is absent. That record is the lead's, written with `--accept-volume` at integration by the ruling. The other four modules pass: render 2,227,569 against 2,317,649, decode 2,430,025 against 2,551,302, decode gzip 1,040,624 against 1,092,972, video 3,094,062 against 3,247,089, and mpeg2 3,186,039 against 3,336,838.
- **Pass 4 D2, the wasm32 clippy lines.** Every wasm32 clippy line of the wasm gate (`bin/ocelli.sh:488-500`) exits 0 on HEAD: the video and mpeg2 lines with the unstable-apis cfg, and the volume-worker line. The F-247 fix b8fa4f4f came in through the merge e314cc71. The only warnings printed are in the vendored `openjph-core` and `ritk-codecs`, which `--no-deps` does not deny.
- **Pass 4 S2, the facts match.**
  - `fresh_adapter_decision` (`probe.rs:751-770`) now requires the whole `AdapterFacts`, `Limits` and `Features` to be equal. `ResolvedAdapter::open` passes `self.adapter.limits()` and `fresh.limits()`, and also `features()`.
  - Checked against the pinned source in the cargo registry. `Adapter::limits` and `features` are `src/api/adapter.rs:159-166`. On browser WebGPU they are `map_wgt_limits` and `map_wgt_features` (`src/backend/webgpu.rs:835-918`, `1819-1825`). `Cargo.lock` pins `wgpu-types` 30.0.1, whose `Limits` derives `PartialEq`.
  - The two new host tests are red without the widened comparison, see Mutations. The doc's wording is N2.
- **Pass 4 S1, the tier C branch.** The row now keys on the bind reply's `gpu` field. That turns out to key on the outcome under test, and D1 below gives the measurement.
- **Pass 4 S3, the first-draw camera.**
  - `observePlaneCamera` holds the page's resize sender over a coronal to oblique switch and asserts three bands of the held draw. Removing `show_plane`'s `set_view` turns it red, see Mutations.
  - **The hand values recompute from `ortho.rs` and the fixture.**
    - `oblique_plane` (`ortho.rs:544-611`) over the coronal base at 0 degrees keeps `CORONAL_VIEW_RIGHT` (1,0,0) as the display row and the negated `CORONAL_VIEW_UP` (0,0,-1) as the display column (`ortho.rs:352-353`).
    - The centre is the voxel centre (23.5, 15.5, 47.5). The corner projections are 23.5 and 47.5, so `odd_sample_count` takes 47 + 1 = 48 to 49 columns and 95 + 1 = 96 to 97 rows at the smallest spacing, 1 mm.
    - The origin is centre minus 24 along +x and minus 48 along -z, which is (-0.5, 15.5, 95.5). So pixel (c, r) sits at patient (c - 0.5, 15.5, 95.5 - r).
    - On series #1 (IPP z = 5k, stored 1024 + 10 column + 20k, intercept -1024) the modality value is 10(c - 0.5) + 20(95.5 - r) / 5 = 10c + 377 - 4r.
    - **The absent census.** Row 0 reads k 19.1, whose stencil touches slice 20, and `present.test(20)` is false (`lib.rs:497-500`). Row 96 reads k -0.1, which `u32_from_nonneg_floor` refuses. Column 0 reads i -0.5. Column 48 reads i 47.5, whose upper neighbour 48 fails `container_at`. That gives 49 + 49 + 95 + 95 = 288.
    - **The held fit.** min(340 / 49, 709 / 97) = 6.939 makes the rect 673.1 tall, with its top at 17.96 and its bottom at 691.04.
    - **The released refit.** With the cell 709 tall and at least 358.2 wide, min(w / 49, 709 / 97) = 7.309 gives floor(49 * 7.309) = 358 by floor(97 * 7.309) = 709, matching the brief's 358 by 709.
    - **The saturated band.** Under 40/400 LINEAR the output saturates above 39.5 + 199.5 = 239 (PS3.3 C.11.2.1.2), and 387 - 4r stays at or above 255 through r = 33.
  - What the row's last assertion proves is S2.
- **Pass 4 N1 to N3.**
  - N1: the trap row asserts the respawn by name before `waitFacts`.
  - N2: Rust pins 43, 44 and 45 (`volume.rs:6748-6752`), and the JS vocabulary row pins 45.
  - N3: the camera test comment gives 71.17 and 637.83.
- **Tiers A and B still bind and draw.**
  - `mpr.mjs`'s tier row reports a GPU tier, 3 adapter requests and 2 device opens.
  - `probe.mjs`'s bind answered `{"ok":true,"gpu":1}`, with 192,848 nonzero pixels in the 272 by 709 coronal bitmap and the bottom row reading 102 at x 0.
  - `gate gpu`, alone, is ALL GREEN.

## Defects

**D1. A WebGPU host that silently resolves tier C passes the tier row.**
- `observeTier` (`mpr.mjs:765-774`) now takes the tier C branch whenever the bind answers `ok: true, gpu: 0`. That reply is the outcome the row exists to test. It is not evidence about whether the worker resolved an adapter.
- Mutation: in `canvas.rs`'s `resolved_tier`, keep the `resolve_adapter` call but drop the adapter and answer `("C", None)`. Then rebuild `pkg-volume`.
- On this WebGPU host `mpr.mjs` exits 0 and prints "tier row: the worker resolved no WebGPU adapter, the cell ended on tier C and drew through the CPU raster". The S3 row and every other row stay green too.
- A tier that changes silently on a GPU host is exactly what D-07 forbids and what pass 3 D1 made this row catch. Under the pass 4 wording it was red, because `navigator.gpu` was present.
- The row already collects the worker realm's `requestAdapter` results in `gpuLines` through `GPU_COUNT_WRAP`. The ruling's "whether the worker resolved an adapter" is that answer: a non-null `requestAdapter` in the worker realm demands `gpu: 1`, and only a null one may take the tier C branch.

**D2. The oblique angle inputs can never be shown, so a user cannot change an oblique plane's angle.**
- The `.mpr-angle` labels carry `hidden` (`page.html:1032-1033`). `syncVolumeBar` toggles `hidden` on the inputs, `dom.mprAngleX` and `dom.mprAngleY` (`page.html:14131-14132`, `16054-16055`), and never on their labels.
- Measured in the browser with the cell in oblique mode: each label has `hidden` true, each input has `hidden` false, `checkVisibility()` is false and the rect is 0 by 0. Playwright's `fill` on `.mpr-angle-x` times out after 3 s.
- This belongs to this slice. Scope item 2 (`F-203-design.md:241-245`) puts "an oblique angle input" among the per-cell controls. The data-flow row "MPR cell, oblique requested | Two angles in degrees" (`F-203-design.md:1029`) takes its two angles from it. Slice D part 2 (b3707a09) wrote the bar and the toggle. It was not introduced by this round.
- No acceptance row watches it:
  - AC2 (`:1095`) is the constructor and the sampling.
  - AC6, AC7, AC8 and AC16 (`:1099-1109`) mention oblique only as a plane kind or a refusal.
  - AC18 (`:1111`) asks for a per-cell orientation mode, and `mpr.mjs` drives that through the select.
  - So every row passes with the plane fixed at 0 and 0 degrees.
- **Fix.** Toggle the labels, or move the class onto the inputs. Add an `mpr.mjs` row that types an angle into the visible input and sees a new plane message and new facts. That row would also be the angle-step case pass 4 S3 named.

## Smells

**S1. The resize borrows the bind's `device-open` name for refusals that are not a device open.**
- The status line says "device-open" for an oversize surface on a device that is open and drawing (measured above) and for a zero dpr.
- On tier C, where no device exists, the worker guard maps the tier C arm's free text to the same name. That covers the `device_extent` text (`volume.rs:3712-3713`, `map_err(|error| error.to_string())`) and `worker_result`'s "the volume worker is busy" (`volume.rs:3610`).
- The code is fixed and nonzero, so pass 4 D1's leak is closed. The name misdirects a person reading the status line, though, and a resize-specific name in the one table, or `ExtentUnavailable` mapped to its own name, would say what happened.
- The Rust `map_err` half is watched by nothing on its own, because the worker guard produces the same reply without it.

**S2. The S3 row's "released refit lands at the facts box" assertion holds without the release.**
- `volumeFitCanvas` sets the canvas CSS box and records `mprSentWidth` before the held sender is called (`page.html:15878-15895`). Restoring the sender therefore sends nothing.
- `hold.mjs` measured this. The resize count stayed at 1 from the coronal entry through the held switch and 3 s after the release. The bitmap stayed at the held 272 by 709 while the CSS box read 287 by 709.
- The row's `waitForFunction` and `planeBox` read the CSS rect (`mpr.mjs:367-371`, `985-991`), so the last assertion would pass with the restore line deleted.
- Set `mprResizeDirty` and schedule after the restore, and assert the bitmap extent, or drop the claim. The refit path itself is watched by pass 3 D4's rows.

## Nitpicks

**N1. "The 48 and 96 mm extents" in the S3 row's header comment and assertion message (`mpr.mjs:927`) are the raw counts, not the extents.** The projected extents are 47 and 95 mm. `odd_sample_count` adds 1 to get 48 and 96, then rounds up to 49 and 97.

**N2. `fresh_adapter_decision`'s doc (`probe.rs:728-743`) still reads as identity.**
- Its first paragraph still says "the same adapter by facts".
- The new paragraph says the full limits and features "are what still separates" two adapters, but two adapters equal in all three still match.
- On browser WebGPU `map_wgt_features` reports only the `FEATURES_MAPPING` subset, and `map_wgt_limits` fills several fields with `Limits::default()`.
- One sentence saying the match compares what wgpu reports, and does not establish identity or re-run the fill-rate evidence, would be exact.

## Mutations

| Mutation | Row | Result |
|---|---|---|
| D1: `runResize` back to `named(error, "the resize refused by name")` | vitest `volume-worker.test.ts` | red: "answers a resize rejection the vocabulary does not name with device-open", expected 'viewport table is busy: wgpu surface …' to be 'device-open' |
| S2: `fresh_adapter_decision` compares `AdapterFacts` only | `cargo test -p ocelli-render --lib fresh_adapter` | red: `a_fresh_adapter_differing_in_one_limit_is_refused_by_name` (`probe.rs:1332`) and `…_one_feature_…` (`probe.rs:1365`) |
| S3: `show_plane`'s `set_view` removed, `pkg-volume` rebuilt | `mpr.mjs` | red at `mpr.mjs:971`: "the rows below the held plane rect are the clear byte 0, the rect's bottom edge at y 691" |
| D1 above: `resolved_tier` answers C after resolving an adapter, `pkg-volume` rebuilt | `mpr.mjs` | green, exit 0, the defect |

Each was restored with `git checkout`, and `pkg-volume` was rebuilt and confirmed by the full `gate viewer-browser` run below. The volume trap probe build that `mpr.mjs` rebuilt under the tier C mutation was rebuilt again from the restored source by that gate run (`crates/ocelli-wasm/target/volume-trap-probe`, which git ignores).

An incidental observation, not counted: after the probe's zero-dpr refusal, which follows a 20000-px one, a later switch to oblique answered `graph-refused`. A legitimate resize after the oversize refusal recovered, and the oblique then drew. `sized` sets the bitmap before `configure_viewport` refuses (`canvas.rs:154-160`), which predates this round, and the page never sends either input.

## Commands

Host commands used `CARGO_TARGET_DIR=/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/target-f203c-rev`, and wasm32 commands used `…/target-f203c-rev-wasm`. Node ran under `env -u NODE_OPTIONS`, because the preload module NODE_OPTIONS names does not exist. A first `gate guards` run without it failed on that missing preload, and the rerun under `env -u NODE_OPTIONS` is the result below.

| Command | Result |
|---|---|
| `cargo test -p ocelli-render` | 288 pass |
| `cargo clippy -p ocelli-render --all-targets -- -D warnings` | exit 0 |
| `bin/ocelli.sh gate gpu`, alone | ALL GREEN |
| `cargo test -p ocelli-wasm --no-default-features --features volume-worker` | 148 lib (5 ignored) plus 5 and 4 pass |
| `cargo clippy -p ocelli-wasm --no-default-features --features volume-worker --all-targets -- -D warnings` | exit 0 |
| wasm32 clippy, `video-worker` with the unstable-apis cfg | exit 0 |
| wasm32 clippy, `mpeg2-worker` with the unstable-apis cfg | exit 0 |
| wasm32 clippy, `volume-worker` | exit 0 |
| `bin/ocelli.sh wasm`, `wasm-decode`, `wasm-video`, `wasm-mpeg2`, `wasm-volume` | all exit 0 |
| `python3 scripts/pin_and_size_check.py --with-size` | exit 1, only the absent `ci/wasm-volume-size.json`, the lead's record at integration |
| `cargo test -p ocelli-folder-viewer` | 646 pass |
| `cargo clippy -p ocelli-folder-viewer --all-targets -- -D warnings` | exit 0 |
| `cargo fmt --all --check` | clean |
| `npm run lint` | clean |
| `npx tsc --build --force` | exit 0 |
| `npx vitest run packages/core` | 1269 pass |
| `npx vitest run examples/folder-viewer` | 649 pass |
| `node examples/folder-viewer/tests/browser/mpr.mjs` | exit 0, the tier row on a GPU tier with 3 adapter requests and 2 device opens, the S3 row green |
| `bin/ocelli.sh gate viewer-browser` | ALL GREEN, the tier row on a GPU tier |
| `python3 scripts/guard_census.py` | exit 0, 0 watched by nothing |
| `bin/ocelli.sh gate guards` | ALL GREEN |
| `bin/ocelli.sh gate docs` | ALL GREEN |
| `python3 scripts/prose_check.py` | clean over 2133 files |
| duplicate declaration scan of `page.html` | no duplicates |
