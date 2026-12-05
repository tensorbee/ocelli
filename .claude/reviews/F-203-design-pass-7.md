# F-203 design review, pass 7

- Plan: `.claude/plans/F-203-design.md`, 1831 lines
- sha256: `6c1600545bf52f1d41ac4b66b87b2fb3f6dc19628b69bd7213eb709575e9fda9`
- Branch: `sprint/s49`, HEAD `fdcdad63`, plan modified in the working tree
- Reviewer: independent adversarial design reviewer, read only
- Prior pass: `.claude/reviews/F-203-design-pass-6.md` (2 defects, 2 smells, 1 nitpick), plan sha256 `17c7c8e2...`
- Every ruling section was treated as binding, including "Lead rulings for design pass 6" at 1821-1831
- Scope: the hunks addressing pass 6, checked against the tree

## Counts

Defect 0, Smell 2, Nitpick 1. Verdict: not ready for implementation, on two blocking smells. Both fixes are additions to the write set and the LLD impact text, with no design change.

## Pass 6 disposition

| Finding | Disposition | Evidence |
|---------|-------------|----------|
| P6-D1 | Closed | Order stated at 754-763, consumer map 1008, AC7 1097, Tests 1436: `set_voi` before the first `show_ortho` and after a series replace, then `set_voi`, `show_ortho`, `tick`. Verified in the tree: `register` gives a `PreApplied` route `ContentKind::PreApplied` (`graph.rs:1394-1397`) and creates the GPU slot (`graph.rs:2121-2142`), so `set_voi` before any upload does not refuse `ViewportNotRebound` (`graph.rs:2757-2764`). It records the series pair in `stack.voi` (`graph.rs:2818`) and marks stale (`graph.rs:2825-2836`). The following upload's `pre_apply` reads that recorded pair (`graph.rs:3265-3268`) and clears `content_stale` (`graph.rs:3346-3348`). The order therefore draws 170 on the first plane. The pinning row (1436) is checkable: a single viewport on its target is first into it, so `frame_load_op` clears black (`graph.rs:5200-5212`) and the stale tick reads byte 0. `stack_pass()` identity pair at `canvas.rs:346-347` and the `PreApplied` registration at `canvas.rs:277-283` verified |
| P6-D2 | Closed | AC12 1102 moves the `show_ortho` oversize assertion to an `#[ignore]`d ocelli-render adapter test, one texel wider than `max_texture_dimension_2d`, previous texture and upload count unchanged. AC16 1106 and Tests 1439 limit the host test to the worker's answer. Approach step 4 1157-1160 and Verification 1321, 1338 agree. `Upload::from_extent` runs before any write (`graph.rs:3159-3164`) and returns `ExtentUnavailable` above the limit (`graph.rs:511-512`). The Tests table omits the row, nitpick P7-N1 |
| P6-S1 | Closed | `background: Background` on `show_ortho`, `Background::Refuse` for named planes and `Background::Mask` for obliques, placeholder 0.0 at each absent texel so `upload.accepts` passes, the `&[u8]` mask to the new group 1 binding in the same upload (710-718, 735-738, write set 1280-1288). Host assertion now over the worker's choice (AC7 1097, Tests 1439). `show_ortho` signature at `graph.rs:4140-4146`, `present_plane` at `ortho.rs:49-64`, `upload.accepts` at `graph.rs:3164` verified. The signature change's effect on existing callers is new finding P7-S1 |
| P6-S2 | Closed | Worker's own `CAPACITY` 8 table in the host-compiled part of volume.rs, refusing a ninth cell before any bind on every tier, canvas `row_index` as second line (442-446, AC23 1113, Tests 1439). `CAPACITY` at `canvas.rs:26`, `row_index` at `canvas.rs:152-159` verified |
| P6-N1 | Closed | Lines 801-806 cite `frame_presentation.rs:305-316` and `preview.rs:2088`. `frame_voi_function` at `frame_presentation.rs:305-316` and `request.window_function.unwrap_or(VoiFunction::Linear)` at `preview.rs:2088` verified |

## New findings

### P7-S1. Smell. The `show_ortho` and `present_plane` signature change breaks existing tests the plan calls an unchanged regression, and they are outside the write set

Plan lines 710-718 (the new `background` parameter on `show_ortho` and the mode on `present_plane`), write set 1280-1288, Tests regression row 1437 ("Existing `ocelli-render` library regression, not F-203's code ... existing suite").

Evidence. `grep -n "show_ortho\|present_plane" crates/ocelli-render/tests/ortho.rs` gives `show_ortho` calls with four arguments at 316, 334, 383, 399, 443 and `present_plane` calls at 31, 38, 54, 71. `crates/ocelli-render/tests/oblique.rs` calls `present_plane` at 25, 39, 47, 57, and its 57 call asserts `PlaneIncomplete` on an oblique plane with an absent sample, which is exactly the case whose mode the plan changes. `examples/folder-viewer/src/more.html:384` shows the old `present_plane(tier, &axial, |samples| upload(samples))` call. None of the three files is in the write set, so the "existing suite" regression row cannot compile unchanged, and an implementer editing `oblique.rs:57` freely could pass `Background::Mask` there and drop the only existing assertion that an absent oblique sample is refused in refuse mode.

Fix. Add `crates/ocelli-render/tests/ortho.rs` and `crates/ocelli-render/tests/oblique.rs` to the write set as a mechanical update passing `Background::Refuse` at every existing call, every assertion unchanged, and state that in row 1437. Add the `more.html:384-387` snippet and sentence to the user-documentation hunk with the new parameter.

### P7-S2. Smell. The LLD impact leaves four LLD sentences that F-203 makes false

Plan LLD impact 1474-1492, which names only the consumer paragraph for `docs/lld/viewport.md` and the five functions for `docs/lld/volumes.md`.

Evidence. `docs/lld/volumes.md:226-228` says tier A and B display "adds no shader and no second upload". `docs/lld/viewport.md:281-283` says "An `Absent` sample returns `PlaneIncomplete`, and `upload_stored` is not called" unconditionally, `:285` says "`show_ortho` adds no pass variant", and `:291-292` says "This file does not add a second GPU upload". The plan adds a presence mask to `GRAPH_WGSL`'s `fs_main` and group 1 layout, a second texture write in the same upload, and a mask mode in which an absent sample uploads the placeholder. The as-built LLD would describe the pre-F-203 shader and refusal as current.

Fix. In the LLD impact, state that `docs/lld/volumes.md:226-228` and `docs/lld/viewport.md:281-292` are rewritten: the shader gains the presence mask after the LUT, the upload writes the mask beside the stored texture, a non-orthographic upload binds an all-present mask, and `PlaneIncomplete` holds under `Background::Refuse` while `Background::Mask` uploads the placeholder with byte 0 drawn at absent texels.

### P7-N1. Nitpick. The Tests table does not list AC12's oversize adapter row

Plan Tests row 1436 (the ocelli-render fixture). AC12 1102, Approach step 4 1157-1160 and Verification 1321 and 1338 say the oversize refusal rides that fixture, but row 1436 names only the background, window and stale rows. Fix: add to row 1436 "and AC12's oversize row: an `OrthoImage` one texel wider than `max_texture_dimension_2d` returns `OrthoError::Upload(UploadError::ExtentUnavailable)`, the previous texture and the upload count unchanged".

## Commands run

- `shasum -a 256 .claude/plans/F-203-design.md`, `git diff --stat` over the plan
- `grep -n` in the plan for `set_voi`, `Background`, `mask`, `CAPACITY`, `oversize`, `ExtentUnavailable`, `preview.rs`, `frame_presentation`, and `sed -n` over 430-520, 695-810, 1150-1162, 1270-1300, 1315-1342, 1395-1439, 1470-1495, 1805-1831
- `sed -n` over `crates/ocelli-render/src/graph.rs` (450-460, 505-515, 1389-1415, 2111-2170, 2725-2840, 3150-3170, 3255-3275, 3330-3352, 4118-4165, 4865-4905, 5100-5122, 5200-5219), `grep -n content_stale` in it
- `sed -n` over `crates/ocelli-render/src/ortho.rs:40-70`, `crates/ocelli-wasm/src/canvas.rs` (20-45, 148-160, 272-290, 338-355), `examples/folder-viewer/src/preview.rs:2084-2090`, `crates/ocelli-dicom/src/frame_presentation.rs:300-318`
- `grep -rn "show_ortho\|present_plane("` over `crates`, `examples`, `packages`, `docs/lld`, `tools`, `scripts`, and `sed -n` over `crates/ocelli-render/tests/oblique.rs:10-62`, `docs/lld/volumes.md:222-232`, `docs/lld/viewport.md:275-292`
