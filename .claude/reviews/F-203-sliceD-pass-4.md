F-203 slice D, pass 4: 3 defects, 3 smells, 3 nitpicks.

Verdict: not clean.

Reviewed HEAD 66d2199c (fix round 3) in `ocelli-wt/f203c` against `.claude/reviews/F-203-sliceD-pass-3.md` and "Lead rulings after slice D review pass 3" in `.claude/plans/F-203-design.md`. This is a review only and nothing was fixed. Every mutation was applied in place, run, and restored with `git checkout`, and `pkg-volume` was rebuilt after each Rust mutation. `git status` shows only this file beside the untracked `.venv`, `node_modules` and `tools/bench/node_modules` that were already there. The `target/f216-runs` and `target/f245-launcher-debug` directories that `cargo test -p ocelli-folder-viewer` and `gate viewer-browser` wrote at the worktree root were removed.

Browser evidence came from `mpr.mjs` and from three probes in the reviewer's own scratch directory (`rev-f203c-d4`): `gpuprobe.mjs`, pass 3's worker-realm counter of every `GPU.requestAdapter` and `GPUAdapter.requestDevice` call, extended with a bounding box of the drawn pixels, a window resize (`RESIZE=1`) and a mode change (`MODE2`), and `presetprobe.mjs`, the same counter around the MPR preset's three cells. The fixture was pass 2's three synthetic series (`rev-f203c-d2/series`). Each viewer was stopped by the PID it printed.

## Tiers A and B

**The fresh adapter fixes the bind, and tiers A and B now draw in a browser on this host.**

- Each wgpu call was checked against the pinned `wgpu-30.0.1` in the cargo registry:
  - `Instance::request_adapter(&RequestAdapterOptions)` returns `Result<Adapter, RequestAdapterError>` (`src/api/instance.rs:167-173`), so the `map_err` into `DeviceError::Refused` is typed correctly.
  - The WebGPU backend's `request_adapter` (`src/backend/webgpu.rs:1661`) maps the power preference and the surface, and `request_device` goes straight to `GPUAdapter.requestDevice`.
  - `Adapter::limits`, `get_info` and `get_downlevel_capabilities` are the calls `facts_of` already made.
  - The one-device rule is `src/api/adapter.rs:44-47`, as cited.
- **The facts match.**
  - `fresh_adapter_decision` compares the whole `AdapterFacts` through the derived `PartialEq`: backend, device type, name, driver, driver info, compute shaders, WebGPU compliance, `max_tex_3d` and `max_buffer`.
  - Those are every input the tier decision reads. `candidate_tier` reads the backend and compute shaders, the software verdict reads the type and the names, and the caps read the two limits.
  - So a fresh adapter on a different tier cannot pass.
  - The fresh options are the enumeration's: the WebGL path keeps its compatible surface in `ResolvedAdapter`, and every other path keeps the default options.
  - Vendor and device IDs are not in the facts at all. See S2 for what that leaves on browser WebGPU.
- **Native is unchanged in behaviour.**
  - On non-wasm32, `open` binds `adapter = &self.adapter` and passes `required_limits: adapter.limits()`, the same calls as before.
  - `compatible_surface` is `None` on every native constructor.
  - `WebGlOpened`'s surface moved into `ResolvedAdapter`, after `instance` and `adapter` in declaration order, so it still drops after them.
  - `fresh_adapter_decision` compiles only on wasm32 and under test.
  - `cargo test -p ocelli-render` passes 286 tests and `gate gpu` is green.
- **`GpuContext::recover`** (`gpu.rs:479`) still calls `adapter.open()`, so on wasm32 it asks for a fresh adapter too. This was checked by reading only: no browser row can lose a device on purpose, because a deliberate `destroy` is refused by design.
- **One detection per worker.**
  - `resolved_tier` now resolves through `resolve_adapter` and stores the adapter, and `open_session` takes it rather than detecting again. On a refusal it puts the adapter back.
  - Measured with `gpuprobe.mjs`, one coronal entry:
    - +19 ms two `requestAdapter` calls and `requestDevice("ocelli tier probe")` on adapter #2.
    - +10025 ms `requestAdapter` adapter #3 and `requestDevice("ocelli device")` on #3, ok.
    - The bind answered `ok: true, gpu: 1` at 10044 ms, down from pass 3's 20044 ms.
  - `presetprobe.mjs`, the MPR preset over three cells:
    - Still one tier probe, three adapter requests and two device opens for the worker.
    - Six bind replies, all `ok: true, gpu: 1`.
    - The worker's FIFO dispatch (`volume-worker.js:264`) serialises the binds, so the take-and-restore in `open_session` has no concurrent caller.
  - The remaining 10 s is the busy wait the ruling filed separately, F-291 on the sprint tip.
- **D4, the fit.**
  - Coronal facts 48 by 20 at 0.8 mm and 5 mm are a 38.4 by 100 mm plane.
  - In the 272 by 709 cell the scale is min(272 / 38.4, 709 / 100) = 7.083, so the plane is 272 by 708.3 device pixels, letterboxed by 0.35 px. The drawn bounding box is `[0, 0, 271, 708]`.
  - After a window resize to a 182 by 475 cell the scale is 4.740, the plane is 474.0 tall with a 0.5 px top margin, and the box is `[0, 1, 181, 473]`.
  - The preset's axial 321 by 214, sagittal 181 by 709 and coronal 272 by 709 cells each fill their own box.
  - The bottom row at y 700 reads 102 at x 0, pass 3's hand value at k 0 under 40/400 LINEAR (PS3.3 C.11.2.1.2).
- **The tier row is red without the fix.**
  - Mutation: drop the wasm32 `fresh_adapter()` line in `ResolvedAdapter::open` so wasm32 opens the retained adapter, then rebuild `pkg-volume`.
  - `mpr.mjs` exits 1 at `mpr.mjs:761`: "the bind answers a GPU tier with WebGPU enabled, a refusal is a red row and not an untested tier, the tier row, got refusal {"kind":"status","ok":false,"viewport":0,"code":45,"name":"device-open","id":1}".
  - That same run shows D2's fix end to end on the real consumed-adapter failure. Restored, rebuilt, green.
- **Shared users of `ocelli-render`.**
  - The render worker never requests an adapter (`render-worker.js:9-11`). `gate viewer-browser` is ALL GREEN with `worker.mjs`'s AC14 counters among its arms.
  - The native tier B suites (`tier_b.rs`, `view.rs` through `resolve_native_gl`) run in `cargo test -p ocelli-render` and `gate gpu`. Both are green.
  - The wasm32 tier B candidate, `tools/tier-b/run.mjs`, now goes through the fresh adapter with its compatible surface. It exits 0: "tier B section 18.3 and the stage-one pairs matched within 0.001 format R32Float", renderer ANGLE Metal on Apple M4 Max.
  - `packages/core/offscreen-canvas.mjs` on SwiftShader resolves tier C and exits 0 with 200 by 100 and 125 by 63.

## Defects

**D1. The resize path still echoes the canvas table's raw text as a refusal name with code 0, the same class D2 closed for the bind.**
- `resizeVolumeCanvas`'s GPU arm (`volume.rs:3766`) propagates `crate::canvas::resize_offscreen_canvas(...)?` unmapped. Its errors are the canvas table's free text: "tier C opens no device, so no surface was attached", "viewport table is busy", "this viewport has no surface", and `reconfigure_surface`'s `error.to_string()` (`canvas.rs:145-147`), which is graph and wgpu text.
- `runResize` (`volume-worker.js:928-931`) turns any string rejection into `named(error, …)`, so the name is that text and `refusalCodeOf` answers 0.
- `volumeSendResize` (`page.html:15565-15575`) shows it through `volumeRefuseSentence` as "The volume route refused: <text>." in the status line.
- The worker header forbids exception text, and D2's own fix comment says "code 0 is never a bind reply's code". The resize is the next message on the same canvas.
- **Fix.** Map the resize's canvas-table rejection to a fixed name with a nonzero code in the one table, the way `attach_volume_canvas` now maps to `device-open`. Apply the same `refusalCodeOf(error) !== 0 ? error : …` guard in `runResize`, and add a vitest row that feeds free text to `resizeVolumeCanvas`.

**D2. The wasm gate's volume-worker wasm32 clippy line is red, so F-203 cannot integrate with `gate wasm` green.** The command was run exactly as `bin/ocelli.sh` lines 498-500 run it, `cargo clippy -p ocelli-wasm --target wasm32-unknown-unknown --no-default-features --features volume-worker --no-deps -- -D warnings`, and it exits 101 with:

```
error: unused "map closure" when calling `Result::map_or_else` value
    --> crates/ocelli-wasm/src/session.rs:2134:13
     |
2134 | /             session
2135 | |                 .accept_presentation_mask(ticket, len, enable, index, epoch, content)
2136 | |                 .map_or_else(super::accept_answer, |accepted| accepted)
     | |_______________________________________________________________________^
     |
     = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.97.0/index.html#unnecessary_result_map_or_else
     = note: `-D clippy::unnecessary-result-map-or-else` implied by `-D warnings`
     = help: to override `-D warnings` add `#[allow(clippy::unnecessary_result_map_or_else)]`
help: consider using `unwrap_or_else`
     |
2136 -                 .map_or_else(super::accept_answer, |accepted| accepted)
2136 +                 .unwrap_or_else(super::accept_answer)
     |

error: this lint expectation is unfulfilled
    --> crates/ocelli-wasm/src/session.rs:2119:9
     |
2119 |         clippy::too_many_arguments,
     |         ^^^^^^^^^^^^^^^^^^^^^^^^^^
     |
     = note: a wasm-bindgen export takes the frame's identity as flat numbers, as commit_cached_frame does
     = note: `-D unfulfilled-lint-expectations` implied by `-D warnings`
     = help: to override `-D warnings` add `#[allow(unfulfilled_lint_expectations)]`

error: could not compile `ocelli-wasm` (lib) due to 2 previous errors
```

- **The cause is not F-203's code.**
  - `session.rs` is byte-identical between HEAD and the sprint tip (`git diff sprint/s49 66d2199c -- crates/ocelli-wasm/src/session.rs` is empty), and unchanged since the merge base 9b247fcf.
  - The export is F-247's (1f38191c), behind `#[cfg(not(feature = "video-worker"))]`.
- **The sprint tip e1d71508 has the same latent lints, and no gate there sees them.**
  - The tip's wasm gate lints only the video and mpeg2 builds on wasm32, and both enable `video-worker`, which compiles the export out.
  - The tip has no `volume-worker` feature and no volume clippy line, which F-203 slice C1 (ba423e44) added.
  - Measured on a `git archive` export of the tip: `cargo clippy -p ocelli-wasm --target wasm32-unknown-unknown --no-deps -- -D warnings` (the default render-worker build) exits 101 with the same two errors at `session.rs:2134:13` and `session.rs:2119:9`.
  - So the sprint carries the defect, and F-203 is the first gate line to compile it.
- The video and mpeg2 wasm32 lines are green on HEAD.
- **What must change.**
  - In `session.rs`: `.unwrap_or_else(super::accept_answer)` in place of the `map_or_else`.
  - Also in `session.rs`: an `#[expect(clippy::too_many_arguments)]` that holds on both targets. It is fulfilled on the host, where the host clippy is green, and unfulfilled on wasm32. A target-scoped `cfg_attr(not(target_arch = "wasm32"), expect(…))` would do it, or whatever form the lead rules.
  - The change lands either on the sprint as a fix to F-247's export or inside F-203 with that ownership said. Both are a lead ruling, because the file belongs to neither the slice nor its diff.

**D3. `python3 scripts/pin_and_size_check.py --with-size` exits 1 with five complaints, so the wasm gate is red at its next line too.** Verbatim, after the five builds:

```
FAIL: pin or size gate
  ci/wasm-volume-size.json is absent. Record the measured volume module with `python3 scripts/pin_and_size_check.py --accept-volume` after `bin/ocelli.sh wasm-volume`. Do not invent the byte count.
  volume bindings export accept_presentation_mask, which the volume module does not declare
  volume bindings export volume_extents, which the volume module does not declare
  volume bindings export volume_refusal_code, which the volume module does not declare
  volume bindings export volume_residency, which the volume module does not declare
```

- The other four modules pass. Render is 2,226,513 bytes against a ceiling of 2,317,649, decode 2,430,025 against 2,551,302, decode gzip 1,040,624 against 1,092,972, video 3,093,006 against 3,247,089, and mpeg2 3,184,983 against 3,336,838. `pkg-volume` is 4,358,406 bytes.
- **Provenance.**
  - `volume_extents`, `volume_residency` and `volume_refusal_code` are F-203's own exports from slice D fix round 1 (534cef71), never added to `VOLUME_EXPORTS` (`pin_and_size_check.py:733`).
  - `accept_presentation_mask` is F-247's session export (on the tip), which the volume build compiles because it is not `video-worker`.
  - The absent record is the lead's measurement to take.
- **The sprint tip has none of these.** Its `pin_and_size_check.py` has no volume check at all, with 0 occurrences of "volume", because F-203 brought the check. So all five are F-203's to clear before integration.
- **What must change.**
  - Add the three volume exports to `VOLUME_EXPORTS` under the volume surface, and `accept_presentation_mask` under the session surface, with the slice that answers for each. That keeps AC14's exact-set rule honest rather than loosened.
  - The lead records `ci/wasm-volume-size.json` with `--accept-volume` in the sprint's idle-host measurement batch. The reviewer ran no `--accept` flag.

## Smells

**S1. The tier row's no-adapter branch keys on `navigator.gpu` in the page, not on an adapter.**
- `observeTier` (`mpr.mjs:752`) takes the tier C branch only when `navigator.gpu` is absent in the main realm.
- With `--enable-unsafe-webgpu` the object is present even when `requestAdapter()` answers null: a blocklisted GPU, or a host with the flag and no device.
- That host goes red on "the bind answers a GPU tier" rather than "ends on tier C and says so", which is the ruling's last sentence.
- Pass 3 D1 named the worker realm. `await navigator.gpu?.requestAdapter()` being non-null is the test the ruling describes.

**S2. On browser WebGPU the facts match is weaker than its doc says.**
- The pinned `map_adapter_info` (`wgpu-30.0.1/src/backend/webgpu.rs:920-939`) fills `name` from `GPUAdapterInfo.description` and `device_type` from `isFallbackAdapter` only. Vendor and device are fixed at 0, and driver and driver info are empty.
- So on tier A, `fresh_adapter_decision` compares the description, the fallback flag and two limits. Two hardware adapters whose description is empty and whose `max_texture_dimension_3d` and `max_buffer_size` agree are equal by facts.
- The tier cannot change that way, because both would be A, non-fallback. The fill-rate evidence the detection measured on the candidate is not re-established, though, and the doc's "the same adapter by facts" reads as identity.
- Either say so in `ResolvedAdapter`'s doc, or compare the full `adapter.limits()` and `features()` as well, which is cheap and needs no wgpu field it does not have.

**S3. The first-draw `set_view` in `show_plane` is watched by nothing.**
- Mutation: replace the `set_view(… plane_camera(css_width, css_height, image) …)` in `show_plane` (`volume.rs:4031-4038`) with a no-op, then rebuild `pkg-volume`.
- `mpr.mjs` exits 0 with the tier row's hand pixels matching. A coronal-to-sagittal switch still fits, with sagittal 181 by 709 and box `[0, 1, 180, 707]`.
- The facts-aspect resize's refit in `resizeVolumeCanvas` carries every fit the browser shows today. So the first draw's own camera, and the re-show's in `volumeRecover`, could regress with every row green.
- A plane change that keeps the cell's box but changes the grid, an oblique angle step for example, sends no resize and is exactly where the first-draw camera is the only one. A row on that change would close it.

## Nitpicks

**N1. D3's red is a timeout, not a named assertion.** With mutation D8b (the prepare removed from `volumeSetMode`) `mpr.mjs` goes red at the right place, `observeTrap`'s `waitFacts` after the mode change (`mpr.mjs:878`). The message is "page.waitForFunction: Timeout 40000ms exceeded." rather than a line naming D8. The row now fails for its own reason, which is what pass 3 asked. A named assertion on `after.worker` before the wait would say why.

**N2. Codes 43, 44 and 45 have no Rust pin.**
- `the_plane_refusal_vocabulary_keeps_one_code_per_name` (`volume.rs:6699`) pins codes through 42.
- The JS vocabulary row pins 44 but not 45. 45 is asserted only by the new D2 vitest row.
- S3 is answered, since the Rust table now carries both names, but a renumber in Rust would still pass every row.

**N3. `the_gpu_plane_camera_fits_the_plane_to_the_cell`'s comment rounds its own hand values.**
- It says "image y 0 on 354.5 - 283.5 = 71" and "image y 20 lands on canvas y 638". The plane is 566.67 tall, so its edges are 71.17 and 637.83.
- The assertion `(e * 638.0 + f - 20.0).abs() < 1e-2` passes on 0.006, and it would pass on 0.009.
- Write the exact edges.

## Checked and clean

- **Pass 3 D1.**
  - The tier row asserts a GPU tier, the facts (48 by 20, 1 mm by 5 mm), dpr 1, six hand-computed display bytes at fitted positions (102, 205, 255, 255, 217, 255 under 40/400 LINEAR, PS3.3 C.11.2.1.2), a presented event, and one tier probe, two device opens, three adapter requests and no failed device request.
  - The hand bytes recompute: ((0 - 39.5) / 399 + 0.5) * 255 = 102.25, (120.5 / 399 + 0.5) * 255 = 204.51, (140.5 / 399 + 0.5) * 255 = 217.29, and 320 and 470 saturate.
  - The row is red without the fix, see Tiers A and B.
- **Pass 3 D2.**
  - `attach_volume_canvas` maps every canvas-table rejection to `device-open`, code 45. The worker maps any non-vocabulary string to the same name.
  - The real browser run under the mutation showed `{"code":45,"name":"device-open"}` with no exception text.
  - Reverting the worker guard turns the new vitest row red: "answers a bind rejection the vocabulary does not name with device-open".
  - The resize sibling is D1 above.
- **Pass 3 D3.** The trap row drives the mode change straight after the trap. D8b is red (N1).
- **Pass 3 D4.** Fitted on entry, after a resize, after a mode change and on all three preset cells, see Tiers A and B. S3 is the unwatched half.
- **Pass 3 D5.** `more.html` now says the page transfers each slice's bytes to the worker when it stages them.
- **Pass 3 S1 to S3.**
  - S1: the unarmed row lists `/lib/volume-trap-probe/ocelli_wasm.js` and `ocelli_wasm_bg.wasm`.
  - S2: the plan's message contract names the `events` reply.
  - S3: `FileWindowIndex` 44 and `DeviceOpen` 45 stand in the Rust table.
- **Pass 3 S4.** No flake this pass: `cargo test -p ocelli-folder-viewer` passed 645 tests on the first run.
- **Pass 3 N1 to N3.**
  - N1: the header says the acquired index is the staged stack position the worker maps.
  - N2: the comments name the coronal axis and extent 32.
  - N3: the refusal branch and its comment are gone.
- **Item 5, `cargo fmt -p ocelli-wasm`.**
  - `git show --stat HEAD` lists only `canvas.rs` and `volume.rs` under `crates/ocelli-wasm`.
  - Every hunk in both files is this round's logical change, with no reflow of untouched lines.
  - `cargo fmt --all --check` is clean.
- **Pixels and arithmetic.**
  - `plane_camera` reuses `View::fit` and `camera_matrix`, the tier C slot's own rule, so the page adds no fit arithmetic.
  - The tier row computes its sample positions in the test from the facts and the canvas extent.
- **Commands.** Host commands used `CARGO_TARGET_DIR=/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/target-f203c-rev`, and wasm32 commands used `…/target-f203c-rev-wasm`. Node ran under `env -u NODE_OPTIONS`, because the preload module NODE_OPTIONS names does not exist.

  | Command | Result |
  |---|---|
  | `cargo test -p ocelli-render` | 286 pass |
  | `cargo clippy -p ocelli-render --all-targets -- -D warnings` | exit 0 |
  | `bin/ocelli.sh gate gpu`, alone | ALL GREEN |
  | `cargo test -p ocelli-wasm --no-default-features --features volume-worker` | 148 lib (5 ignored) plus 5 and 4 pass |
  | `cargo clippy -p ocelli-wasm --no-default-features --features volume-worker --all-targets -- -D warnings` | exit 0 |
  | wasm32 clippy, `video-worker` with the unstable-apis cfg | exit 0 |
  | wasm32 clippy, `mpeg2-worker` with the unstable-apis cfg | exit 0 |
  | wasm32 clippy, `volume-worker` | exit 101, D2 |
  | `bin/ocelli.sh wasm`, `wasm-decode`, `wasm-video`, `wasm-mpeg2`, `wasm-volume` | all exit 0 |
  | `python3 scripts/pin_and_size_check.py --with-size` | exit 1, D3 |
  | `cargo test -p ocelli-folder-viewer` | 645 pass |
  | `cargo clippy -p ocelli-folder-viewer --all-targets -- -D warnings` | exit 0 |
  | `cargo fmt --all --check` | clean |
  | `npm run lint` | clean |
  | `npx tsc --build --force` | exit 0 |
  | `npx vitest run packages/core` | 1269 pass |
  | `npx vitest run examples/folder-viewer` | 641 pass |
  | `node examples/folder-viewer/tests/browser/mpr.mjs` | exit 0, the tier row on a GPU tier with 3 adapter requests and 2 device opens |
  | `node tools/tier-b/run.mjs` | exit 0, tier B within 0.001 |
  | `node packages/core/offscreen-canvas.mjs` | exit 0 |
  | `bin/ocelli.sh gate viewer-browser` | ALL GREEN, the tier row on a GPU tier |
  | `python3 scripts/guard_census.py` | exit 0, 0 watched by nothing |
  | `bin/ocelli.sh gate guards` | ALL GREEN |
  | `bin/ocelli.sh gate docs` | ALL GREEN |
  | `python3 scripts/prose_check.py` | clean over 2127 files |
  | duplicate declaration scan of `page.html` | no duplicates |
