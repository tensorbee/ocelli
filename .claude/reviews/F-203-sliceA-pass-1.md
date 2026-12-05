# F-203 slice A review, pass 1

**Reviewed**: branch work/f-203-vol-glm-s49, HEAD ce1198201efe274c75e211ed8122aa53698a77de against HEAD~1 0ee199ad9609805ccfbdcf8eccf0f162d84d03f1, `git write-tree` e71b0a9471f9433200175e3f17e74a2b55e9883a, worktree /Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/f203v, clean before and after (`git diff --quiet HEAD` exit 0)
**Author / reviewer**: implementer another model (GLM per the commit context, not independently established). Reviewer Claude Opus 5.5 as an independent subagent. It did not write the diff.
**Result**: 1 defect, 3 smells, 3 nitpicks

## Commands and exits

CARGO_TARGET_DIR=/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/target-f203v throughout.

| Command | Exit |
|---------|------|
| `cargo test -p ocelli-volume` | 0, every suite green |
| `cargo clippy -p ocelli-volume --all-targets -- -D warnings` | 0 |
| `cargo check -p ocelli-volume --target wasm32-unknown-unknown` | 0 |
| `rustfmt --check --edition 2024` over the six changed .rs files | 0 |
| `bin/ocelli.sh gate docs` | 0 |
| `bin/ocelli.sh gate nostd` | 0 |
| `bin/ocelli.sh gate prose` | 0 |
| `cargo tree -p ocelli-volume -e normal`, count of ocelli-dicom | 0 |
| reviewer repro `review_repro.rs` (copied in, run, removed) | 101, the D1 trigger |
| mutation script `mutate.py`, 29 mutations, each on a backup copy, restored and `cmp`'d | 0 |

Logs: clippy.log, wasm.log, fmt.log, gate-docs.log, gate-nostd.log, gate-prose.log, mutations.txt in this directory.

## Hand recomputation, independent of the code

- PS3.3 C.7.6.2.1-1 with PixelSpacing `0.8\1.6`: P = IPP + i * 1.6 * X + j * 0.8 * Y. Fixture N voxel (2,1,1) = (3.2, 0.8, 10.0), spacing [1.6, 0.8, 10.0], axial pixel (2,1) = 112. Agrees with mpr_planes.rs.
- Slice spacing: IPP projections on N = X cross Y = (0,0,1) are 0, 10, 20, gap 10.0. Fixture P: N = (1,0,0) x (0,0,-1) = (0,1,0), projections 0, 10, 20. Agrees.
- mprCameraValues.js read at tools/oracle/node_modules/@cornerstonejs/core/dist/esm/constants/mprCameraValues.js, package version 5.8.2: axial up (0,-1,0) right (1,0,0), sagittal up (0,0,1) right (0,1,0), coronal up (0,0,1) right (1,0,0). viewRight x viewUp equals viewPlaneNormal for all three, which is the still-axis direction the code uses. The six constants in ortho.rs match.
- Fixture N sagittal at i = 2 (centre of dims 4 rounds 1.5 up): pixel (1,0) = voxel (2,1,2) = 212, pixel (1,1) = 112, origin (3.2, 0, 20). Coronal j = 1 pixel (3,0) = voxel (3,1,2) = 213. Fixture P sagittal pixel (2,1) = voxel (2,1,2) = 212 at (3.2, 20, -0.8), the volume-axis read 122, patient axial pixel (2,0) = voxel (2,1,0) = 12, acquired pixel (2,0) = 102. All agree.
- Oblique 30 and 30: Rodrigues about x gives up (0, -0.866025, -0.5), column (0, 0.866025, 0.5). Rotating (1,0,0) about that up by 30 degrees gives (0.866025, -0.25, 0.433013). Half extents 2.4*0.866+0.8*0.25+10*0.433 = 6.6086 and 0.8*0.866+10*0.5 = 5.6928, counts 17.52 to 19 and 15.23 to 17. Pixel (10,8) index (1.933013, 0.75, 1.034641) value 112.8971, pixel (9,9) value 124.1603. Agrees. 20 / 0.8 + 1 evaluates to exactly 26.0 in f64, so the zero-degree 27 in the plan holds.

The expected values are the plan's hand-computed table, re-derived here, not the code's output.

## Findings

### D1, Defect. NamedPlane row and column are the camera axes, not the axes the pixels were sampled along

- Path: crates/ocelli-volume/src/ortho.rs, the `Ok(NamedPlane { ... row: view_right, column: -view_up })` return of `named_plane`, and the doc on `NamedPlane` plus docs/lld/volumes.md "Named planes" first paragraph.
- Contract: the doc and the LLD state pixel (c, r) sits at `origin + c * column_mm * row + r * row_mm * column`. The plan (AC8) has the probe compute the patient point from exactly this equation and read the volume there.
- Trigger: any volume whose axes are not exactly the patient axes, the "obliquely acquired volume" the same doc says is served by its nearest volume plane. Repro: Fixture N geometry with IOP rotated 20 degrees about z, `named_plane(Axial)`.
- Expected: image pixel (3,0) shows voxel (3,0,1) = 103 at voxel_world (4.5105, 1.6417, 10.0), and the equation names that point.
- Actual: the equation names (4.8000, 0.0000, 10.0000), and `sample_world` there returns `Absent`. So the probe would read a different point (here outside the volume) than the pixel shows. This is the sprint's named class, a volume-axis image labelled with patient-space geometry.
- Smallest regression: the oblique-acquisition repro above, asserting the plane equation at one non-origin pixel equals `voxel_world` of the index the pixel was sampled from. Fix shape: `row` is `volume.direction.col(row_axis)` negated when `flip_along_row`, `column` likewise for `column_axis`. These equal view right and negated view up exactly on every current fixture, so no existing assertion moves.
- Consumers: slice B's `volume_probe` (AC8) and edge letters (AC6, from the plane's cosines).

### S1, Smell. The row-flip branch of named_plane is never executed by a test

- Path: ortho.rs, `let flip_along_row = volume.direction.col(row_axis).dot(view_right) < 0.0;` and the origin and index terms it controls.
- Trigger: mutation M7, `flip_along_row = false`, survived the whole suite. No fixture has a row axis opposing view right.
- Why it matters: a standard sagittal acquisition, IOP `0\1\0\0\0\-1`, has normal (-1,0,0). Its patient axial and coronal planes run the display row along that normal and must flip it. Dropping the flip draws those planes left-right mirrored, an R and L swap with no failing test.
- Smallest regression: a Fixture S-shaped sagittal acquisition with hand-computed values at one non-symmetric pixel of the patient axial plane.

### S2, Smell. The intercept agreement check is unguarded

- Path: crates/ocelli-volume/src/lib.rs, `group_planes`, `|| record.rescale_intercept.to_bits() != first.rescale_intercept.to_bits()`.
- Trigger: mutation M23, deleting that line, survived. The only disagreement test changes the slope.
- Contract: plan AC7 and Scope, slices disagreeing on slope or intercept refuse by name.
- Smallest regression: one record with intercept -1024 against 0.

### S3, Smell. named_plane fixes the still index at the centre, and the plan's still-index step cannot use it

- Path: ortho.rs `named_plane`, `still_index = nearest_index((still_dim - 1) / 2)`. The function has no index parameter, matching the plan's stated signature.
- Mechanism: the plan also scopes a per-cell still-index control (Scope page controls, state table row "Mode or still-index change", AC16's out-of-range index refusal, bench subject `viewer.mpr_plane_step`). Through this API only the centre plane of a named orientation exists, and `PlaneOutOfRange` is unreachable for any real volume. Slice B must either change this public signature or re-derive the axis, flip and transposition mapping beside it, which is a second copy of the geometry this function exists to own. The plan is internally inconsistent here, so this needs a lead ruling, not an implementer guess. The ruling should also say whether a step counts in volume index order or display order on a flipped still axis.
- Related: `oblique_plane` accepts `index` and ignores it except for a finiteness check, so the same question applies there.

### N1, Nitpick. `ModalityDisagreement` doc claims it covers the LUT form

- lib.rs, the variant doc says the records disagree on slope, intercept "or the modality LUT form". A mixed Rescale and Sequence set returns `ModalityLutSequence`, so the form clause never produces this variant. Delete the clause.

### N2, Nitpick. The plane-only equivalence fixture uses identity arrival order

- plane_records.rs `plane_only_assembly_matches_the_decoded_path` compares `order` [0,1,2] on both paths. Mutation M28 (no sort) went red only through other suites. Feeding the records reversed would make the equivalence row discriminate on its own.

### N3, Nitpick. frame_plane doc says "missing" position, orientation or spacing

- frames.rs, the inputs are fixed arrays, so missing is not representable here. It is the worker's refusal. "Non-finite" is the accurate word for this function.

## Checks with no finding

- `frame_plane` parses no DICOM, takes extracted values, builds through `PixelSpacing::new(row_mm, column_mm)` in DICOM order. ocelli-volume has no ocelli-dicom edge (cargo tree count 0, Cargo.toml unchanged).
- `group_planes` refuses split frame of reference or orientation, a Modality LUT Sequence, a slope disagreement and `ResidencyExceeded` at one byte over, before any decode. Budget equality passes, matching "over the budget". Saturating u64 arithmetic, `try_from` with `unwrap_or(u64::MAX)` fails closed.
- `prepare` is generalised over a private `SliceInput` trait with two implementers (SliceEvidence, PlaneRecord), so the plane-only and decoded paths share sorting, spacing, origin and every refusal. `Volume`, `VolumeCandidate` and `Volume::assemble` unchanged.
- No `as` cast in the diff. The one `#[allow(clippy::too_many_arguments)]` is justified at its site. Rounding decisions: centre index rounds half up through `nearest_index` (stated in its doc), sample counts ceil then round up to odd (stated), both covered by mutations M10 and M19.
- no_std: `gate nostd` and the wasm32 check pass. `DQuat::from_axis_angle` compiles on wasm32.
- docs/lld/volumes.md: every sentence checked against the code, false only where D1 and N1 say.

## Mutation table

| # | Mutation | Result | Caught by |
|---|----------|--------|-----------|
| M1 | frame_plane PixelSpacing swap | red | frame_plane_applies_pixel_spacing_row_then_column, plane_only_assembly |
| M2 | prepare spacing column and row swap | red | ac1, ac2, ac3, ac6, oblique 30 and 30, coronal acquisition, existing suites |
| M3 | slice spacing from a SpacingBetweenSlices value 5.0 | red | ac1, ac3, ac6, coronal acquisition, existing suites |
| M4 | oblique sampled in voxel index order | red | ac2, oblique 30 and 30, existing oblique suites |
| M5 | named plane never transposes | red | coronal acquisition |
| M6 | named plane column flip dropped | red | ac6 |
| M7 | named plane row flip dropped | SURVIVED | none, S1 |
| M8 | named plane column flip inverted | red | ac6, coronal acquisition |
| M9 | patient axial served as volume axis 2 | red | coronal acquisition |
| M10 | still index rounds half down | red | ac6, coronal acquisition |
| M11 | oblique rotation order swapped | red | oblique 30 and 30 |
| M12 | second rotation about the unrotated view up | red | oblique 30 and 30 |
| M13 | first rotation sign reversed | red | oblique 30 and 30 |
| M14 | second rotation sign reversed | red | oblique 30 and 30 |
| M15 | degrees passed as radians | red | oblique 30 and 30 |
| M16 | vertical axis read downward | red | oblique 30 and 30 |
| M17 | centre follows the base index | red | oblique 30 and 30 (base k = 0 row) |
| M18 | oblique spacing not the smallest | red | oblique 30 and 30 |
| M19 | odd rounding dropped | red | oblique 30 and 30 |
| M20 | budget compare `>=` | red | group_planes_refuses_over_residency |
| M21 | residency check removed | red | group_planes_refuses_over_residency |
| M22 | slope agreement dropped | red | group_planes_refuses_a_modality_disagreement |
| M23 | intercept agreement dropped | SURVIVED | none, S2 |
| M24 | Modality LUT Sequence check dropped | red | group_planes_refuses_a_modality_lut_sequence |
| M25 | group_planes orientation check dropped | red | group_planes_refuses_a_two_orientation_set |
| M26 | frame_plane Rows and Columns check dropped | red | frame_plane_refuses_broken_header_values |
| M27 | frame_plane missing Frame of Reference check dropped | red | frame_plane_refuses_broken_header_values |
| M28 | prepare skips the projection sort | red | ac4 and existing suites, not the plane-only row (N2) |
| M29 | named plane origin ignores the column flip | red | ac6 |

## Not exercised

The worker-path twins (AC3 over real DICOM bytes, AC6 letters, AC8 probe), every tier A, B and C draw, and the browser rows are slice B and later, outside this diff. No GPU evidence.

## Counts

F-203 slice A, pass 1: 1 defect, 3 smells, 3 nitpicks.

## Verdict

Not clean. D1 and S1 to S3 block. S3 needs a lead ruling before slice B.
