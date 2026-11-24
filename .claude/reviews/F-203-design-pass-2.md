# F-203 design review, pass 2

File: `.claude/plans/F-203-design.md` (749 lines)
sha256: `a300737048c6fcad755ae8d0710b3d8745bef6e21104bc4562f6b81cb2213265`
Pass 1 record: `.claude/reviews/F-203-design-pass-1.md`, sha256 `e6b469f251e70323998e98a7605768d02cf633e35ba4413fc5e05c0b91fb0dc7`
Branch: `sprint/s49`, HEAD `410a747f`
Reviewer: independent adversarial design review, read only

The lead rulings at plan lines 683-750 are binding. Open question 1 is held for the operator and is not counted. Its options are checked under N-N3.

## What was verified and holds

- cornerstone3D is 5.8.2 (`tools/oracle/node_modules/@cornerstonejs/core/package.json:3`). `grep -rl MPR_CAMERA_VALUES` finds `dist/esm/constants/mprCameraValues.js`. Lines 2-18 hold axial normal `[0,0,-1]` up `[0,-1,0]` right `[1,0,0]`, sagittal normal `[1,0,0]` up `[0,0,1]` right `[0,1,0]`, coronal normal `[0,-1,0]` up `[0,0,1]` right `[1,0,0]`. The plan's quotation at lines 244-247 is exact. Display column direction `-viewUp` (line 253) is the right sign for a top-to-bottom row index.
- `ocelli-volume`: `bytes_per_voxel` `lib.rs:63`, `group_volumes` 148, `lateral_length` 510, `TiltedVolume::assemble` 526, `construct` 605, loop 609-623, `place` 638, `LATERAL_BOUND_MM` 878, `prepare` and `TooFewSlices` 897-899, sort 937-941, `DuplicatePosition` 951-952, shear refusal 960-966, gaps 988, spacing 1034-1037, origin 1039-1042, `order` 1043, `VolumeKey` 1104, `VolumeCache` 1113-1146, `get` 1135. `ortho.rs`: equation doc 15-20, `ObliquePlane` 22-37, `Axial` 43-46, `PlaneSample` 59-66, `OrthoImage` 70-80, `impl Volume` 83, `reslice` 120, mapping 121-134, `Vec::new` 135, `reslice_oblique` 165, `fill_oblique` 178, `ObliquePlane` refusal 180, `with_capacity` 182, `in_range` 225. Only `Volume` has `reslice*` (`grep -rn "fn reslice" crates/`).
- `PixelSpacing::new(row_mm, column_mm)` `image_plane.rs:82`, `ImagePlane` 131-141, `DecodedFrame::new` `image.rs:315-319`, `tests/construct.rs:48-66`, `Lru::insert` refusal `lru.rs:177-184`, `present_plane` `ocelli-render/src/ortho.rs:49-65` with the tier C refusal 54-56, `present_cpu_plane` 108-136 with the linear refusal 116-118, `render-worker.js:7-11`, `Cargo.toml:13-28` (no `ocelli-volume`).
- Viewer: route table `serve.rs:593-668`, `/file` calls `insert_posted` at `serve.rs:2587`, defined `held.rs:1582-1610` (fresh id per post, page token stored), `/forget` both forms 2831-2865, `/series-window` doc 2867-2877, `/dicweb/instance` 781-792 calling `dicomweb::instance_reply`. `preview.rs`: `Preview` 141-191, window pair fields 178-184, `HeldFrame` 761-799, `LutChain::new` 1749-1750, `finish_preview` 1790 reading `held.facts`, `orientation_letters` 3187-3210, `direction_letter` 3218, `opposite` 3234. `page.html`: picker 898-908, folder input 1064, batching comment 1133-1136, help 1246 and 1265, `countedFilePost` 4677-4684, `greyAspect` 5521-5525, aspect use 6463-6466, `paintGrey` 7302.
- Docs: `CURRENT_SPRINT.md:61` holds both quoted sentences and the F-242 refusal quotation, line 65 the idle-host rule. `BACKLOG.md` rows 205, 206, 216, 339, 358, 429, 430, 433, 440-445 and `allocation.json:2693` say what the plan cites. `docs/lld/volumes.md:5-8,30-34,99`, `viewport.md:277-287,306`, `feature-availability.md:36`, `cache.md:182`, `benchmarks.md:691-698`, `subjects.json` rows 164-212, `design.md:293-295` all match.
- `LutChain::apply(Stored)` exists (`lut.rs:637`) and `Stored` is `f32` (`ocelli-core/src/value.rs:16`).

Hand arithmetic, recomputed from C.7.6.2.1-1 with PixelSpacing `0.8\1.6` (0.8 is the row spacing and rides the column cosine, 1.6 the column spacing and rides the row cosine), IOP `1\0\0\0\1\0`, IPP `(0,0,10k)`, value `100k + 10j + i`, volume `spacing [1.6, 0.8, 10.0]`:

| Row | Recomputed | Plan |
|-----|-----------|------|
| AC1 `voxel_world([2,1,1])` | `2*1.6*(1,0,0) + 1*0.8*(0,1,0) + 1*10*(0,0,1)` = `(3.2, 0.8, 10.0)` | agrees |
| AC1 swapped | `(1.6, 1.6, 10.0)` | agrees |
| AC1 axial pixel (2,1) at k=1 | 112, `column_mm` 1.6, `row_mm` 0.8 | agrees |
| AC2 pixel (2,1) | `(3.2, 0, 10)` gives index `(2,0,1)`, 102. Transposed voxel `(2,1,0)` = 12 | agrees |
| AC2 second plane | `(0.8,0,10)` gives index `(0.5,0,1)`, `(100+101)/2` = 100.5 | agrees |
| AC3 | `spacing[2]` 10.0, coronal `row_mm` 10.0 | agrees |
| AC4 | origin `(0,0,0)`, axial 0 holds `10j + i`, arrival order gives `(0,0,20)` | agrees |
| AC5 | cosine `10/sqrt(100.09)` = 0.99955, lateral `(0.3,0,0)` | agrees |
| Sagittal and coronal facts | sagittal `column_mm` 0.8 `row_mm` 10.0, coronal 1.6 and 10.0 (`ortho.rs:126-133`) | agrees |
| Fixture P (AC6) | slice normal `(1,0,0) x (0,0,-1)` = `(0,1,0)`. IPP `(0,0,10k)` projects to 0 for every k | wrong, see N-D2 |
| AC10 30 degrees | no values in the plan to check | see D7 |
| Plane readout position | no values in the plan to check | see D5 |

## Pass 1 disposition

| Pass 1 | Disposition | Evidence |
|--------|-------------|----------|
| D1 `finish_preview` stamps acquired geometry | Closed | Plan 278-294 and 361 give the plane its own post-pass with `OrthoImage` width, height and spacing, letters from plane cosines, overlays and shutters named not applied. Route row 597 asserts sagittal 0.8 and 10.0 and coronal 1.6 and 10.0. Expected letters and aspect values are still unstated, carried as N-N4 |
| D2 plane names are volume axes | Closed as a direction | Plan 238-257, AC6 432, Parity 609-614 now name patient-space planes from `mprCameraValues.js:2-18` and say no reference pixel comparison is made. The construction it chose has two new defects, N-D1 and N-D2, and a gap, N-S5 |
| D3 AC2 wrong value | Closed | Plan 428 and 590 give 12 and name the 100.5 plane's role |
| D4 conversion undesigned | Closed on substance | Plan 206-221 designs the conversion and its refusals, adds `ocelli-volume` to the write set, and AC3 429 moves to a route test over DICOM bytes with `0.8\1.6`, gaps 10 and SBS 5.0. The function is still called "One named function" with no name or file, carried in N-S1 |
| D5 readout and per-frame tools | Open | Plan 312-317, 363-364 and AC11 437 design the provider and the refusals, but lead ruling D5 (721-726) requires "a hand-computed position fixture" and none exists: AC7 433 says "matching the hand table for one named pixel of each plane" and the plan has no such table (`grep -n "hand table" .claude/plans/F-203-design.md` returns 433, 432 and 590 only, and none gives a position). AC11 omits the display shutter and overlay refusals that the ruling requires "each with a test" |
| D6 windowing and modality | Closed on what it asked | Plan 222-237 and 267-277 refuse slope or intercept disagreement and window per sample through `LutChain::apply`. New defect N-D4 on the claim it makes |
| D7 oblique undesigned | Open | See D7 below |
| D8 rulings not in the body | Closed | Preset and per-cell rows (AC7, AC9), F-209 refusal (325-329, 398-401, AC11), `VolumeOverBudget` before `construct` (234-237, AC8), two subjects (460-469, 534-549). Residue in N-S3, N-S4 and N-N2 |
| D9 duplicate post | Closed | Plan 407 states two ids and two holds, matching `held.rs:1589-1600` |
| S1 cache identity | Closed | Plan 295-305 and 408 key on the id set and page token, store both, invalidate on both `/forget` forms, 410 every gone id. A new contradiction is N-S2 |
| S2 tier rows | Closed | Plan 566-574 writes the showcase rows, AC13 observes the remote refusal. Residue N-N1 |
| S3 fixture style | Closed | AC1 427 builds through `group_volumes` and `construct` |
| S4 multi-frame | Closed | Refused by name, plan 359, 387, AC8 |
| S5 LLD impact | Closed | Plan 627-631 |
| N1 story mapping | Closed | Plan 321-325 |
| N2 sprint citations | Closed | Plan 111-113, 128, 421 cite line 61, and 549 cites 65 |
| N3 citation drift | Closed | Every corrected citation checked above |
| N4 third remote option | Closed | Plan 659-668 names it. Its trade-off text is N-N3 |

## Open pass 1 findings, current state

### D5. Defect, open. The plane provider has no hand-computed position fixture, and two ruled refusals have no test

Plan lines 312-317, 363, 433, 437, against lead ruling D5 at lines 721-726.

Evidence: the ruling says "with a hand-computed position fixture" and "Measure, region, histogram, marks, display shutters, overlays and F-209 links refuse by name in an MPR cell, each with a test". AC7 cites a "hand table" the plan does not contain. AC11 lists `/measure`, `/region`, `/histogram`, marks and F-209 link, and omits shutters and overlays. The route row 597 says only "per-frame tool refusals".

Fix: add a Tests fixture row, computed here from `ortho.rs:15-20` on the AC1 volume with the plan's own camera mapping:

- axial at `k = 1`: pixel (2,1) is `(0,0,10) + 2*1.6*(1,0,0) + 1*0.8*(0,1,0)` = `(3.2, 0.8, 10.0)`, value 112
- sagittal at `i = 2`, origin `voxel_world([2,0,2])` = `(3.2, 0, 20)`, row `(0,1,0)`, column `(0,0,-1)`, `column_mm` 0.8, `row_mm` 10: pixel (1,1) is `(3.2, 0.8, 10.0)`, value 112, and pixel (1,0) is `(3.2, 0.8, 20.0)`, value 212
- coronal at `j = 1`, origin `voxel_world([0,1,2])` = `(0, 0.8, 20)`, row `(1,0,0)`, column `(0,0,-1)`, `column_mm` 1.6, `row_mm` 10: pixel (2,1) is `(3.2, 0.8, 10.0)`, value 112

All three planes meet at voxel `(2,1,1)`, which is the cross-check. Wrong implementations rejected: the PixelSpacing swap reads `(1.6, 1.6, 10.0)` on axial, a feet-up sagittal reads `(3.2, 0.8, 0.0)` and value 12 at pixel (1,0), and a provider that reads the acquired slice reads the axial value at the plane pixel. Add shutter and overlay toggle refusals to AC11 with one route or browser row each.

### D7. Defect, open. The oblique constructor contradicts itself, its sign is ambiguous, and its fixture has no values

Plan lines 257-266, 381, 436, 595, against lead ruling D7 at 733-737.

Evidence:
- Centre: line 263 says "centred at the current plane centre", line 266 says "so the centre pixel is the volume centre", line 595 says "centred at the volume centre". These differ whenever the still index is not the middle slice. On the AC1 volume with the base axial at `k = 1` both centres are `(2.4, 0.8, 10.0)`, so the fixture as described cannot tell them apart.
- Sign: "positive following the right-hand rule about each axis in its displayed direction" does not say whether the vertical axis is displayed up (`viewUp`) or down (the column cosine). Computed both ways, rotating the AC1 axial base by 30 degrees about the row `(1,0,0)` gives column `(0, 0.866025, 0.5)` either way, then 30 degrees about the vertical axis gives row `(0.866025, -0.25, 0.433013)` with the axis up and `(0.866025, 0.25, -0.433013)` with it down. One output step right of centre then reads 112.8971 or 110.9689. The text admits both.
- "base plane" is not defined for a cell already in oblique mode or in "acquired" mode.
- AC10 and line 595 say "hand-computed patient points and trilinear values for named pixels" and give none.

Fix: pick one centre (recommend the current plane centre, matching ruling D7 line 735), delete the other two phrasings, and define the base plane as the cell's last named or acquired plane. State the vertical axis as `viewUp` (screen up). Put the table in the plan, for example, under that reading, base axial of AC1 at `k = 1`, `oblique_plane(volume, Axial, 30, 30)`: row `(0.866025, -0.25, 0.433013)`, column `(0, 0.866025, 0.5)`, spacing 0.8, half extents 6.6086 mm and 5.6928 mm, so 19 columns and 17 rows, centre pixel (9,8) at `(2.4, 0.8, 10.0)` value 111.5, pixel (10,8) at `(3.092820, 0.6, 10.346410)` index `(1.933013, 0.75, 1.034641)` value 112.8971, pixel (9,9) at `(2.4, 1.492820, 10.4)` value 124.1603. The data is linear in the index, so trilinear equals `100k + 10j + i` exactly inside the volume. Name what each pixel rejects: the down-axis reading gives 110.9689 at (10,8), degrees passed as radians give column `(0, 0.154251, -0.988032)`, a reversed first rotation gives column `(0, 0.866025, -0.5)`. Add a second row at base `k = 0` so the centre rule is pinned. The implementer verifies these against a run, per the no-unmeasured-numbers rule for tolerances, and these are exact geometry, not tolerances.

## New findings

### N-D1. Defect. Named planes built through `reslice_oblique` lose their far edge as `Absent` on the plan's own fixture, and the plan says only an oblique can do that

Plan lines 249-257 ("Each named plane is produced as an `ObliquePlane` ... through `reslice_oblique`") and 275-276 ("An `Absent` sample ..., which only a user oblique's corners produce on an in-extent plane").

Evidence: `fill_oblique` (`ortho.rs:178-210`) recomputes every index as `dot(direction, patient - origin) / spacing`. `sample_at` (`ortho.rs:236-284`) floors the index and reads the `+1` corner whenever the fraction is not exactly zero, and `container_at` returns `None`, so `Absent`, for a corner at `dims` (`ortho.rs:287-289`). For the AC1 coronal plane the plan's mapping gives row `(1,0,0)` and `column_mm` 1.6, so column 3 sits at `3 * 1.6` = `4.800000000000001` and the index is `4.800000000000001 / 1.6` = `3.0000000000000004` (`python3 -c "print(repr(3*1.6/1.6))"`, and `repr(3*1.6)` prints `4.800000000000001`). Corner `i = 4` is outside `dims[0] = 4`, so every pixel of column 3 is `Absent` and paints as background. `Volume::reslice` does not have this failure, because `voxel_of` (`ortho.rs:356-364`) passes integer indices straight to `sample_at`. On real CT spacings such as 0.488 mm the same round-off lands on either edge.

Fix: produce the axis-aligned named planes in Rust from `Volume::reslice` on the resolved still axis plus an exact output index flip for each display axis whose volume direction opposes `viewRight` or `-viewUp`, so no index is recomputed in floating point. Keep `reslice_oblique` for the user oblique only. Add an AC row: every named plane of the AC1 fixture and of Fixture P has zero `Absent` samples, with coronal `j = 1` pixel (3,0) holding voxel `(3,1,2)` = 213. That row fails on the plan's current design.

### N-D2. Defect. Fixture P cannot be assembled, and the axial case the ruling names has no hand value

Plan line 594 (Fixture P: "IOP `1\0\0\0\0\-1`, three slices with IPP `(0, 0, 10k)`") and AC6 line 432, against lead ruling D2 line 718 ("so a coronal acquisition shows its axial plane correctly").

Evidence: the slice normal is row cross column, `(1,0,0) x (0,0,-1)` = `(0, 1, 0)`. Every IPP `(0,0,10k)` projects to 0 on it, so `prepare` refuses `DuplicatePosition` at `lib.rs:951-952` and no plane is ever drawn. The IPP step lies inside the image plane. Separately, line 248-249 restates the ruling as "a coronally acquired series shows its acquired plane correctly under 'acquired'", which is not the ruling's case, and the fixture row says "hand table is computed" without a table.

Fix: IPP `(0, 10k, 0)`. Then voxel `(i,j,k)` sits at `(1.6i, 10k, -0.8j)` and holds `100k + 10j + i`, with `spacing [1.6, 0.8, 10.0]`. Patient sagittal at `i = 2`: still axis 0, display row along the normal (`viewRight` `(0,1,0)`), display column along the column cosine (`-viewUp` `(0,0,-1)`), width 3, height 3, `column_mm` 10, `row_mm` 0.8, pixel (2,1) = voxel `(2,1,2)` = 212 at `(3.2, 20, -0.8)`. A volume-axis `OrthoPlane::Sagittal { column: 2 }` reads voxel `(2,2,1)` = 122. Patient axial at `j = 1`: still axis 1, row `(1,0,0)` on axis 0, column `(0,1,0)` on axis 2, width 4, height 3, `column_mm` 1.6, `row_mm` 10, pixel (2,0) = voxel `(2,1,0)` = 12. "Acquired" at `k = 1` reads voxel `(2,0,1)` = 102 at the same pixel. Restate line 248-249 as the ruling says it.

### N-D3. Defect. The shared volume and "reassembles on demand" do not survive concurrent first requests, a `/forget` during construction, or a held-file eviction

Plan lines 152-157 and 383 ("three cells ... sharing one cached volume"), 389-390, 409 ("Cache eviction reassembles on demand"), 497 ("reuses the preview decode machinery"), AC7 and AC9.

Evidence, through lifecycles the state table does not list:
- Concurrent first requests. Each connection runs on its own thread (`serve.rs:363`), and the preset's three cells each send a first `/mpr` for one uncached series. Nothing in the plan makes construction single-flight, so up to three `Volume::construct` calls run and allocate at once, two results are displaced at `VolumeCache::insert`, and the byte-size check (234-237) admits each one alone while the peak is three volumes plus their `DecodedFrame` inputs. AC7's "a preset that sets three volumes instead of three cells over one" cannot be observed either way.
- `/forget` during construction. The plan invalidates on `/forget` (389) but says nothing of a construction that finishes after it, which then inserts a volume for ids that no longer exist.
- Eviction then a plane step. Reassembly needs every file of the series held at once. The held LRU defaults to 256 MiB (`held.rs:31`) and holds posted bytes and decoded frames together (`held.rs:5-8`). The plan's 410 row (390) ends at "Last usable view stays" with no repost, while the precedent it cites returns every gone id "so one round of posts covers them all" (`serve.rs:2919`) and the page reposts on 410 (`page.html:4709-4712`). A repost gives new ids, so the id-set key misses and the volume is rebuilt. Where the route's decoded slices live is not stated. `/series-window` says "nothing it decodes is stored" (`serve.rs:2873`). If `/mpr` decodes through the held cache, its own decodes can evict later files of the same series mid-request.

Fix: make construction single-flight per key in the shared viewer state (a constructing marker, later requests for the key wait inside the round permit or refuse busy by name), and hold construction inside one `acquire_round` permit. After `construct`, re-check every id is still held and owned before `insert`, and drop the volume otherwise. State that the route's decodes are not stored, as `/series-window` does. Give the 410 row the page's repost-once-and-retry path. Add state rows and AC9 rows for: three concurrent first requests (one construction counted, observed through a route counter), `/forget` during construction (no entry afterwards), a held file evicted then a plane step (410, one repost round, one rebuild, plane drawn), and a series larger than the held budget (refused by name, not a 410 loop).

### N-D4. Defect. "No integer rounding" is false for a Modality LUT Sequence and silent on the byte, and the windowing fixture has no values

Plan lines 267-277, 362 ("Grey bytes windowed per sample, no integer rounding"), 597, against lead ruling D6 at 727-732 ("Each has a fixture").

Evidence:
- The agreement check (230-231) accepts a series whose slices share a Modality LUT Sequence. `ModalityTransform::apply` then calls `LutDescriptor::lookup` (`lut.rs:251-254`), whose index is the last table input at or below the sample (`lut.rs:185-188`). A fractional sample is floored onto a table step there, and interpolating stored values before a non-linear table is not the table of the interpolated anatomy.
- The per-sample `Display` still becomes a byte through `display_index` (`ocelli-render/src/colour.rs:554`, nearest with ties up), which the plan does not name.
- The route row says "the fractional sample 100.5 windowed without integer rounding" with no window and no expected byte, so it has no hand value.

Fix: refuse a Modality LUT Sequence on a plane by name before construction (or convert each slice to modality values before interpolation and say so), and add that refusal to AC8. Name `display_index` as the byte rule. Give the fixture: slope 1, intercept 0, numeric window centre 101 width 5, LINEAR, PS3.3 C.11.2.1.2.1: `c' = 100.5`, `w' = 4`, `y = ((x - 100.5)/4 + 0.5) * 255`. At the AC2 sample 100.5, `y` = 127.5 and the byte is 128. A floor to 100 gives 95.625, byte 96. A round to 101 gives 159.375, byte 159.

### N-S1. Smell. The write set omits files the design needs, and three new functions and one error have no name or home

Plan lines 206-221, 257-260, 278-290, 409, 503-511.

Evidence: `direction_letter` and `opposite` are private to `preview.rs` (`preview.rs:3218,3234`), so the post-pass "beside the route" needs `preview.rs`. The shared `VolumeCache` must live in the viewer state that `held.rs` owns, as the held LRU does. `/series-window` has its own module (`lib.rs:25`). None of `preview.rs`, `held.rs` or `lib.rs` is in the write set. The conversion is "One named function" with no name, `oblique_plane` and the named-plane resolver have no file, and `VolumeOverBudget` is not a `VolumeError` variant (`lib.rs:169-290`), so whether it is a crate or a viewer error decides whether `docs/lld/volumes.md` changes (line 631 says it does not).

Fix: name the conversion, the resolver and `oblique_plane`, put them in one new viewer module (for example `examples/folder-viewer/src/mpr.rs`), say `VolumeOverBudget` is a viewer error, and add `preview.rs`, `held.rs`, `lib.rs` and the new module to the write set.

### N-S2. Smell. A repeated id is both deduplicated and refused

Plan line 300 (key "derived from the request's sorted, deduplicated file id set"), 388 and AC8 434 ("a duplicate id of one file refuses `DuplicatePosition`").

Evidence: if the route deduplicates the ids it groups, a repeated id never reaches `group_volumes` and draws normally. If it does not, the key and the grouped set differ. AC8 can pass under either implementation.

Fix: refuse a repeated id in the request body by name before any decode, keep `DuplicatePosition` for two distinct ids of one file's bytes, and give each its own AC8 row.

### N-S3. Smell. The over-budget row cannot be produced at the budget the ruling sets

Plan lines 236-237, 386, 409, AC8, against ruling 4 at 699-703.

Evidence: the budget is a constant sized to "the largest corpus series it must hold", and the route and browser tests use 4 by 3 by 3 fixtures. No route test can exceed that constant without a fixture larger than the corpus series, and the ruling's "pinned by a test" for the value is not designed.

Fix: make the volume budget a field of the viewer config with the named constant as its default, as `ViewerConfig.cache_bytes` does (`held.rs:58,74`), set a small budget in the route test, and add one test that pins the constant's value.

### N-S4. Smell. "1 by 3" in this page is one column and three rows

Plan lines 152-157, 307, AC7 433.

Evidence: the picker's "1 by 3" button is `data-columns="1" data-rows="3"` (`page.html:905`), three cells stacked vertically. The plan never says which arrangement the preset sets, so AC7 passes on either.

Fix: state the preset's `data-columns` and `data-rows` and assert them in `mpr.mjs`.

### N-S5. Smell. On an obliquely acquired volume the named plane is the nearest volume plane, not cornerstone's patient plane, and the flip rule covers only the top edge

Plan lines 242-257.

Evidence: line 243-244 picks "the volume axis whose unit direction is nearest that patient axis", while line 244-247 says the display axes "take their directions from" `MPR_CAMERA_VALUES`. On an MR acquired 20 degrees off axis these differ by 20 degrees, and cornerstone's planes are the exact camera vectors. The origin rule states only "the top output row at the superior end", which says nothing for axial (whose up is anterior, `[0,-1,0]`) or for the left edge when a volume axis opposes `viewRight`. Axial's camera values are not quoted.

Fix: state that named planes are the nearest volume planes, name the angular departure from cornerstone in the Parity section, quote axial's values, and state the flip rule per display axis against `viewRight` and `-viewUp`.

### N-S6. Smell. There is no way back from MPR to the stack view

Plan lines 238-241, 379-392, 411, AC12.

Evidence: "acquired" is an MPR mode served by `/mpr` with every per-frame tool refused. No state row or control returns a cell to the stack view, where measure, marks and links work. A cell switched back while a plane is pending is not in the state table.

Fix: add a "stack" mode per cell, a state row for MPR to stack with a pending `/mpr` reply discarded by generation, and an AC9 row for it.

### N-S7. Smell. "First-slice file window" has two meanings under reversed arrival

Plan lines 272-274, 597.

Evidence: AC4 reverses arrival. The first slice in arrival order and the first in sorted order (`order`, `lib.rs:1043`) are then different files with possibly different window pairs.

Fix: say sorted slice 0 (the volume origin slice), and use different window pairs on slices 0 and 2 in the AC4 route fixture.

### N-N1. Nitpick. Tier rows and one test row do not follow the template

Plan lines 566-574 and 596. The template wants three lines, `Tier A (WebGPU)`, `Tier B (WebGL2)`, `Tier C (CPU)`. The Tests row at 596 lists existing `ocelli-render` refusal tests as if they were F-203's.

Fix: write the three lines and mark row 596 as existing library regression.

### N-N2. Nitpick. The two subject definitions omit registry fields

Plan lines 460-469. `subjects.json` `$fields` requires `unit`, `dimensions`, `tiers`, `subject_story` and `feeds`, and `tiers` must not be omitted (D-07). `design.md:293-295` also asks for units and sample validity.

Fix: name each field for both subjects.

### N-N3. Nitpick. Open question 1's third option states one variant's trade-off as the option's

Plan lines 659-668. The page already posts fetched instance bodies to `/dicweb/instance` (`serve.rs:781-792`), so a native-assisted route where the page posts the bodies it fetched needs no native network role. The "byte-fetch role over the network" trade-off belongs only to a variant where the native side fetches. The F-202 posture trade-off holds for both.

Fix: name both variants and their trade-offs.

### N-N4. Nitpick. Expected letters and aspect are not written down

Plan lines 287-290, 432, 597. From `direction_letter` (`preview.rs:3218-3232`) and `orientation_letters`' order: AC1 sagittal left A, right P, top H, bottom F. Coronal left R, right L, top H, bottom F. From `greyAspect` (`page.html:5521-5525`) the sagittal reply gives `aspectX` 1 and `aspectY` 12.5.

Fix: put these values in the route and browser rows.

## Counts

Defects 6 (D5 and D7 open from pass 1, N-D1 to N-D4 new), Smells 7, Nitpicks 4.

## Verdict

Not ready. The fix round closed 16 of the 18 pass 1 findings on substance. But the named-plane path it chose drops the last column of the AC1 coronal plane (N-D1), the coronal acquisition fixture cannot be assembled (N-D2), and the oblique, position and window fixtures still have no hand values (D7, D5, N-D4). The one-volume claim does not hold through concurrent or evicted lifecycles (N-D3). The plan stays draft on these as well as on the held operator question 1.
