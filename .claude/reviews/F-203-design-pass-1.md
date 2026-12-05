# F-203 design review, pass 1

File: `.claude/plans/F-203-design.md`
sha256: `5084f75272d07cc0336950a4f02271224f5b9bcf57c103e882ac3d356f0ab335`
Branch: `sprint/s49`, HEAD `410a747f`
Reviewer: independent adversarial design review, read only

Scope of the check: the template and readiness rules in `.claude/commands/design.md`, every file and line citation, every named function, type, route and test, the hand arithmetic of each fixture row against PS3.3 C.7.6.2 and Equation C.7.6.2.1-1, the project rules, and cornerstone3D 5.8.2 under `tools/oracle/node_modules/@cornerstonejs/core/dist/esm` (version confirmed 5.8.2 in its `package.json`).

Lead rulings 2 to 5 are treated as binding. Open question 1 is held for the operator and is not counted as a finding. Its stated reason is checked under N4.

## What was verified and holds

- `group_volumes` (`lib.rs:148`), `Volume::construct` (`lib.rs:605`), `VolumeKey` (`lib.rs:1104-1107`), `VolumeCache` (`lib.rs:1113-1146`), `VolumeCache::new` (`lib.rs:1119`), `get` (`lib.rs:1135`), `LATERAL_BOUND_MM` (`lib.rs:878`), the shear refusal (`lib.rs:960-966`), the spacing triple (`lib.rs:1034-1037`), origin (`lib.rs:1039-1041`), `order` (`lib.rs:1043`), `place` (`lib.rs:638-655`), `TiltedVolume::assemble` (`lib.rs:526`) and `lateral_length` (`lib.rs:510`) all exist and say what the plan claims.
- `Volume::reslice` (`ortho.rs:120`), `reslice_oblique` (`ortho.rs:165`), `OrthoPlane::Axial { slice: f64 }` (`ortho.rs:43-46`), `OrthoImage` with `column_mm` and `row_mm` (`ortho.rs:70-80`), `voxel_world` (`ortho.rs:88`), `ObliquePlane` and its doc equation (`ortho.rs:15-17`), and `PlaneOutOfRange` from `in_range` (`ortho.rs:225`) exist.
- `PixelSpacing::new(row_mm, column_mm)` keeps DICOM order (`crates/ocelli-pixel/src/image_plane.rs:70-97`), and assembly writes `[column_mm, row_mm, median]`, so `spacing[0]` is PixelSpacing[1] and rides the row cosine, as C.7.6.2.1-1 requires.
- `present_plane` refuses tier C at `crates/ocelli-render/src/ortho.rs:54-56`, `present_cpu_plane` refuses a linear raster at `ortho.rs:116-118`.
- `paintGrey` (`page.html:7302`), the folder input (`page.html:1064`), `POST /file` (`page.html:4680`), the batching comment (`page.html:1134`), the layout picker (`page.html:898-908`) and its help text (`page.html:1265`) exist. `more.html:166,232,354-356` and `use.html:957` say what the plan quotes.
- HLD quotations at `05-rendering.md:20`, `16-volume-representation.md:19-27`, `23-performance-rules.md:20-28`, `B-parity-surface.md:24`, `09-migration.md:24`, `01-purpose-and-scope.md:24`, and `DEVIATIONS.md:24,28` match the tree.
- cornerstone `ViewportType.ORTHOGRAPHIC` at `enums/ViewportType.d.ts:3` and `getCurrentVolumeViewportSlice.d.ts:2` exist.
- Backlog rows 205, 206, 216, 339, 358, 429, 430 and 433 and the dependency statuses are as stated.

Hand arithmetic, recomputed from C.7.6.2.1-1 with PixelSpacing `0.8\1.6` (row spacing 0.8 scales the column cosine, column spacing 1.6 scales the row cosine), IOP `1\0\0\0\1\0`, IPP `(0, 0, 10k)`, value `100k + 10j + i`:

| Row | Recomputed | Plan |
|-----|-----------|------|
| AC1 `voxel_world([2,1,1])` | `(0,0,0) + 2*1.6*(1,0,0) + 1*0.8*(0,1,0) + 1*10*(0,0,1)` = `(3.2, 0.8, 10.0)` | agrees |
| AC1 swapped | `(2*0.8, 1*1.6, 10)` = `(1.6, 1.6, 10.0)` | agrees |
| AC1 axial pixel (2,1) at k=1 | `100 + 10 + 2` = 112, `column_mm` 1.6, `row_mm` 0.8 | agrees |
| AC2 pixel (2,1) | patient `(3.2, 0, 10)`, index `(3.2/1.6, 0/0.8, 10/10)` = `(2, 0, 1)`, value 102 | agrees |
| AC2 wrong value | voxel `(2,1,0)` = `0 + 10 + 2` = **12** | plan says 2, see D3 |
| AC2 second plane | origin `(0.8, 0, 10)` gives index `(0.5, 0, 1)`, `(100 + 101)/2` = 100.5. Under the swap the index is `(1, 0, 1)` = 101, so it distinguishes | agrees |
| AC3 coronal | `column_mm` = spacing[0] = 1.6, `row_mm` = spacing[2] = 10.0 | agrees, but see D4 |
| AC4 | ascending sort puts origin `(0,0,0)`, axial 0 holds `10j + i`. Arrival order gives `(0,0,20)` | agrees |
| AC5 | step `(0.3, 0, 10)`, cosine `10 / sqrt(100.09)` = 0.9995503, lateral `(0.3, 0, 0)` length 0.3 | agrees |

## Findings

### D1. Defect. Reusing `finish_preview` stamps the acquired slice's geometry, mask and calibration onto every plane

Plan lines 194-197 and 238: "return grey bytes through the same `finish_preview` post-pass (`preview.rs:1790`) so overlays, shutter and facts behave identically to the stack route".

Evidence: `sed -n 1790,1830p examples/folder-viewer/src/preview.rs`. `finish_preview` takes a `HeldFrame` and fills `Preview.width` and `height` from `held.width` and `held.height`, `facts` from `held.facts.clone()`, the scale bar from `held.calibration`, and runs `apply_mask_post_pass(held, &mut grey, channels)`, which writes the held frame's overlay and shutter at the frame's source extent. The page then sets `vp.aspectX` and `vp.aspectY` from `greyAspect(grey.facts)` (`page.html:5521-5525`, `page.html:6463-6466`). For a sagittal plane of the AC1 fixture the true spacing is `column_mm` 0.8 and `row_mm` 10.0 (`ortho.rs:128`), but the reply would carry the axial slice's 0.8 and 1.6, so the plane paints at the wrong aspect, by a factor of 6.25 here and about 7 on a 0.7 mm by 5 mm CT. The edge letters would name the axial plane's directions, the scale bar would use the axial calibration, and a 4 by 3 overlay mask would be written into a 3 by 3 sagittal buffer. This is the sprint's defect class, anatomy drawn at the wrong place, and it is invisible in a value check.

Fix: the `/mpr` reply gets its own Rust post-pass. Width, height, `column_mm` and `row_mm` come from the `OrthoImage`. Edge letters come from the plane's own row and column cosines through the existing letter function. Overlays and shutters are named not applied on a resliced plane (PS3.3 C.9.2 and C.7.6.11 describe the acquired image). Add an AC and a route test asserting the sagittal reply's spacing facts (0.8 and 10.0), the coronal reply's (1.6 and 10.0), their edge letters, and the page's `aspectX` and `aspectY` for the sagittal plane.

### D2. Defect. Plane names are volume axes, not patient planes, and the display orientation departs from cornerstone

Plan lines 139-141 (the plane group "axial, sagittal, coronal") and 237 (`OrthoPlane::Axial`), against lead ruling 2 line 485-486, "acquired, axial, sagittal, coronal or oblique".

Evidence: `ortho.rs:39-56` and `voxel_of` at `ortho.rs:356-364`. `OrthoPlane::Axial` holds the volume's slice index still, which is the acquired plane whatever the acquisition. On a sagittally or coronally acquired series the control labelled "axial" shows a sagittal or coronal image. Ruling 2 lists "acquired" and "axial" as different modes, so the binding ruling already requires patient-space naming that the plan does not design. For an ordinary axial CT (normal `(0,0,1)`, sorted ascending, so `k = 0` is the most inferior slice), `Sagittal` and `Coronal` put `k` on output rows, so row 0 at the top of the canvas is inferior and the patient is drawn feet up. cornerstone 5.8.2 `constants/mprCameraValues.js` sets `viewUp: [0, 0, 1]` for both sagittal and coronal, superior at the top, and defines all three planes in patient space (`viewPlaneNormal` axial `[0,0,-1]`, sagittal `[1,0,0]`, coronal `[0,-1,0]`). The Parity section (lines 418-426) claims the ORTHOGRAPHIC entry with "correct patient-space sampling" without stating either difference or any comparison against the reference.

Fix: define each named plane in patient space in Rust: axial, sagittal and coronal are planes whose normal is the patient axis named, with viewRight and viewUp taken from `MPR_CAMERA_VALUES`, produced either by choosing and flipping the volume axis whose direction is nearest that patient axis or by `reslice_oblique` with those cosines. "Acquired" is `OrthoPlane::Axial`. Add a fixture with a coronal acquisition (IOP `1\0\0\0\0\-1`) where the expected sagittal pixel is hand-computed, and a row asserting superior at the top of the sagittal and coronal planes of the axial fixture. The Parity section names that no cornerstone pixel comparison is made in this story, which is internal consistency and not external parity.

### D3. Defect. AC2's wrong-implementation value is arithmetically wrong

Plan line 287 "reads voxel (2,1,0) value 2" and line 407 "The transposed voxel (2,1,0) holds 2".

Evidence: the fixture defines the stored value as `100k + 10j + i` (line 406). Voxel `(i=2, j=1, k=0)` is `0 + 10 + 2` = 12. Value 2 is voxel `(2,0,0)`. The phrase "sampling in voxel index order" also does not say which index the wrong implementation reads.

Fix: write the value as 12, and name the wrong implementation exactly, for example "treats output pixel `(c, r)` as voxel `(c, r, 0)` and reads 12 at pixel (2,1)". Because the AC2 plane coincides with the coronal plane `j = 0`, also name the 100.5 plane as the row that rejects a sampler that snaps to the nearest ortho plane, since pixel (2,1) alone cannot.

### D4. Defect. The spacing-tag and PixelSpacing-order tests sit where the defects cannot occur, and the route where they can occur has no geometry fixture

Plan lines 186-188 ("decode the stack's slices with the existing preview decode machinery, group with `group_volumes`"), 288 and 408 (AC3), 333-336 (source dependencies).

Evidence:
- `grep -n "DecodedFrame\|ocelli_volume" examples/folder-viewer/src/*.rs examples/folder-viewer/Cargo.toml` returns nothing. The viewer does not depend on `ocelli-volume`, and its decode path produces `HeldFrame` (`preview.rs:761-800`), which carries no `ImagePlane`, no IPP and no frame of reference. The route must parse IPP, IOP, PixelSpacing and FrameOfReferenceUID from each file and call `DecodedFrame::new(description, plane, samples)` (`crates/ocelli-cache/src/image.rs:315`) through `PixelSpacing::new(row_mm, column_mm)`. That new conversion is the only place in F-203 where the two values of `0.8\1.6` can be swapped or a `SpacingBetweenSlices` value can be substituted, and the plan does not design it. The `FrameOfReferenceUid` the viewer already has is `ocelli_viewport::link::FrameOfReferenceUid` (`link.rs:29`), a different type from `ocelli_volume::FrameOfReferenceUid` (`lib.rs:46`).
- AC3 says "The AC1 metadata carries SpacingBetweenSlices (0018,0088) = 5.0". `ImagePlane` holds only position, orientation, spacing and dimensions (`image_plane.rs:131-140`), and the crate reads no tag (`lib.rs:5-8`, `docs/lld/volumes.md:5-8`). A crate test has nowhere to put the 5.0, so it passes on right and wrong code alike.
- AC1's crate test re-proves behaviour already pinned by `crates/ocelli-volume/tests/construct.rs:83` (row spacing 0.5, column spacing 1.0).

Fix: name the conversion (a function in the viewer, its inputs, its refusals) and add `ocelli-volume` to `examples/folder-viewer/Cargo.toml` in the write set. Move AC3, and add an AC1 route twin, into `examples/folder-viewer/tests/mpr.rs`: the fixture files are written as DICOM bytes with PixelSpacing text `0.8\1.6`, IPP gaps of 10.0 and a SpacingBetweenSlices element of 5.0, posted through `/file`, and the `/mpr` replies are asserted on axial `column_mm` 1.6 and `row_mm` 0.8, coronal `row_mm` 10.0, and one grey sample per plane computed by hand through the stated window. Keep the crate rows as regression rows and say they are.

### D5. Defect. AC6 depends on a patient-position readout that does not exist, and the per-frame tools are not mapped for MPR mode

Plan line 291 "read one patient position through the existing readout that matches the hand table", line 227-229 (stack route, marks and links "not modified"), and the consumer map at lines 233-241.

Evidence: `grep -n -i "patient position\|LPS\|patient point\|world" examples/folder-viewer/src/value.rs serve.rs page.html` finds no patient-position readout. The drag probe help text (`page.html:1246`) says the readout shows "the column and row, counted from 1, and the modality value". `/value` reads one held frame by file id and frame number (`serve.rs:2007-2040`), as do `/measure`, `/region` and `/histogram`. In MPR mode the page would send plane pixel coordinates against the acquired file id, so the probe, lengths, areas, ROI statistics and marks would read the acquired slice at the wrong place. None of these consumers is in the map, and the state table has no row for a tool used in MPR mode.

Fix: add consumer rows for `/value`, `/measure`, `/region`, `/histogram`, marks and F-209 link in MPR mode, each either refused by name in MPR mode with the stack state kept, or served from the plane through a named Rust provider. If AC6 keeps a position observation, design the provider (patient point of plane pixel `(c, r)` from the `OrthoImage` geometry, computed in Rust and returned in the reply) and give the hand value for one named pixel of each plane.

### D6. Defect. Windowing a resliced plane is not specified, and one slice's modality transform is applied to the whole volume

Plan lines 192-194 and 238: "window through the one `LutChain` the preview builds (`preview.rs:1749-1761`)" and "`stored_sample_table` (`preview.rs:1757-1758`)", "Same chain, same PS3.3 C.11 rules as the stack route".

Evidence:
- `LutChain::stored_sample_table` builds one entry per integer bit pattern (`crates/ocelli-pixel/src/lut.rs:662-675`). Trilinear plane samples are fractional `f32` (AC2's own 100.5) or `Absent` (`ortho.rs:59-65`). Indexing the table needs a rounding decision the plan does not state, and CLAUDE.md requires every rounding decision to be named and checked. `grey_from_table` and `grey_from_samples` read `held` pixels, not a plane.
- `LutChain::new(recipe.modality.clone(), ...)` is built from one held frame's recipe (`preview.rs:1749-1751`). `group_volumes` groups on frame of reference and orientation only (`lib.rs:148-165`), `prepare` checks dimensions, kind and in-plane spacing only (`lib.rs:897-925`), and `docs/lld/volumes.md:99` says construct "applies no modality or VOI LUT". A series whose slices differ in Rescale Slope or Intercept, routine on PET and seen on CT, would be interpolated in stored units and mapped through one slice's slope, a quietly wrong value. cornerstone builds a volume in modality units per slice.
- Which slice's file window pair, `window_index` and F-227 automatic window apply to a plane is not stated, and the window pairs are per frame (`preview.rs:178-185`).

Fix: state the plane's chain: refuse by name a candidate whose slices disagree on the modality transform, or convert each slice to modality values before interpolation, with one fixture where two slices carry different slopes. State that plane samples go through `LutChain` per sample (`apply` or `map_into` on `f32`) and not through the integer table, or state the rounding and its PS3.3 basis. Name the window source for a plane (series window from `/series-window`, preset or numeric only) and refuse a file window index on a plane.

### D7. Defect. The oblique plane's construction is undesigned arithmetic with no fixture

Plan lines 185 ("for oblique, the plane parameters"), 253, 294 (AC9) and ruling 3 (line 491, angles about the volume's own axes).

Evidence: `ObliquePlane` needs `origin`, `row`, `column`, `columns`, `rows`, `column_mm` and `row_mm` (`ortho.rs:22-37`). The plan does not say where angles become cosines (page or Rust), the rotation order and sign, the units, the plane's centre, its extent or its output spacing. If the page computes the cosines, that is geometry arithmetic in JavaScript, which the plan itself forbids at line 197. AC2 is axis-aligned (row `(1,0,0)`, column `(0,0,1)`), so no fixture exercises a rotation. AC9's "match the hand table at the same patient points" has no hand table for an angle.

Fix: put angle-to-plane construction in one Rust function with a stated signature, rotation order, sign convention, degree or radian unit, centre (for example the volume centre from `voxel_world` of `(dims - 1) / 2`), extent rule and output spacing rule. Add a fixture at a non-zero angle, for example 30 degrees about the volume's column axis over the AC1 volume, with hand-computed patient points and trilinear values for named pixels, and the wrong implementations it rejects (degrees passed as radians, rotation sign reversed, row and column cosines swapped).

### D8. Defect. Binding rulings 2, 4 and 5 are not carried into the body, so the body contradicts them

Plan lines 143-145 ("One viewport switches ... A separate multi-viewport MPR layout is not built"), 270 ("one viewer panel"), 291-293 (AC6 to AC8), 362-371 ("F-203 claims no new performance axis"), against rulings 2, 4 and 5 (lines 485-502).

Evidence:
- Ruling 2 makes MPR a per-cell orientation mode with a 1 by 3 preset. No AC covers the preset, per-cell orientation, three cells sharing one cached volume, or a cross-cell lifecycle (one cell's series change, `/forget` while another cell's plane is pending). F-209's link and reference lines (`link.rs:51,72,113`) read per-frame plane tokens, so three linked cells of one series would compare an MPR cell as if it showed an acquired frame. Line 209 says F-209 is "reused, not extended" while line 258-261 says reference lines read positions from the volume geometry, and the two cannot both hold.
- Ruling 4 requires an over-budget refusal by name. No error is named and no AC exists. `Lru::insert` hands a too-large entry back in `Admission::refused` (`crates/ocelli-cache/src/lru.rs:162-182`), which happens after `Volume::construct` has already allocated the whole store.
- Ruling 5 requires two new bench subjects with runners. The Verification section still says none is registered, and design.md (lines 168-172 and 292-295) requires workload, release build, start and end events and clock for a timing row.

Fix: rewrite items 3 and the ownership row for ruling 2, add ACs for the 1 by 3 preset, per-cell orientation and the cross-cell lifecycle, and state what F-209 link does with an MPR cell (refused by name or extended). Name the over-budget error, check `dims * bytes_per_voxel` against the budget after `Volume::assemble` and before `construct`, and add a route test that keeps the last plane. Define both subjects in `tools/bench/subjects.json` terms: workload (the corpus series named), start event (the `/mpr` request issue), end event (the plane's `paintGrey` commit), clock, release build, no threshold, measured in the end-of-sprint batch.

### D9. Defect. The ownership table's duplicate-post claim is false

Plan line 267: "Repeat post of the same file gets a fresh id, no double hold".

Evidence: `held.rs:1582-1610`. `insert_posted` calls `allocate_id` and inserts a new `HeldKey::File(id)` entry for every post. Nothing de-duplicates by content, so a repeat post is a second hold of the same bytes until eviction or `/forget`.

Fix: state the actual behaviour (two ids, two holds, the page posts each file once) or remove the clause. If `/mpr` can receive two ids of the same file, `group_volumes` gets a duplicate slice and `Volume::assemble` refuses `DuplicatePosition`, so name that refusal in the state table.

### S1. Smell. Cache identity, revalidation storage and held-file loss are undefined

Plan lines 189-190, 268, 272-277.

Evidence: `SeriesId` is a caller-assigned `u64` and its doc says assigning one to a UID "belongs to whoever owns a study, which is not this crate" (`crates/ocelli-cache/src/image.rs:49-55`). The plan does not say how the route assigns it, whether two pages or two folders holding the same SeriesInstanceUID collide, or where the file id set used for revalidation is stored, since `VolumeCache` stores only `Volume`. `/forget` has a second form, `page <token>`, which forgets every file of a page (`serve.rs:2830-2863`), and the plan names only the id form. A held file evicted from the LRU before the first `/mpr` is not in the state table. `/series-window` already handles a multi-file request with a 410 naming every gone id inside one decode permit, and its doc says "This process keeps no series state" (`serve.rs:2866-2876`), so `/mpr` is the first series state in the process and should say so and follow that precedent. Page token ownership of every named id is not stated.

Fix: define the key (for example a counter assigned per accepted id set and page token), store the id set and page token beside it, invalidate on both `/forget` forms, refuse a gone id with 410 before any decode, validate page ownership of every id, cite `/series-window` as the model, and add a route test for each.

### S2. Smell. Tier rows describe the library rather than the feature this story ships, and remote unavailability has no viewer observation

Plan lines 239-240, 295 (AC10), 387-400.

Evidence: the local route is server-side Rust on every tier, so its answer is the same on A, B and C. The tier A and B rows call it "degraded" and give the reason as the F-202 render worker binding no GPU (`render-worker.js:7-11`), but the local route does not use that worker. AC10's refusals are already pinned by `crates/ocelli-render/tests/cpu_plane.rs:137` and `tests/ortho.rs:444`, and the showcase never calls `present_plane` or `present_cpu_plane`, so AC10 is no evidence for F-203. Remote MPR is unavailable on all three tiers, which the tier rows do not say, and AC12 checks only documentation, so nothing observes that choosing MPR on a DICOMweb source names the refusal and keeps the stack.

Fix: write each tier row for the showcase route: local available and identical on A, B and C through the server reslice, remote unavailable on A, B and C by name. Keep the library facts as a note. Replace AC10 with an observation in `mpr.mjs` that MPR on a remote source refuses by name and keeps the stack frame.

### S3. Smell. AC1 points at a fixture style that bypasses the code under test

Plan line 286: "fixture style of `tests/ortho.rs:143-160`".

Evidence: `crates/ocelli-volume/tests/ortho.rs:150-160` builds the volume by hand and assigns `volume.spacing = [0.5, 2.0, 3.0]` directly. A test written in that style never runs `prepare`, so it cannot detect a swap at `lib.rs:1034-1037`.

Fix: name the construction path (frames built with `PixelSpacing::new(0.8, 1.6)`, through `group_volumes` and `Volume::construct`), as `tests/construct.rs:48-62` does.

### S4. Smell. Multi-frame sources are not addressed

Plan lines 182-185 and 249-256.

Evidence: the request names file ids and the state table assumes one slice per file. An enhanced CT or MR object is one file id with per-frame IPP in functional groups. The plan neither builds a candidate from its frames nor refuses it by name.

Fix: add a state-table row and an AC for a multi-frame source, either supported (one `DecodedFrame` per frame) or refused by name with the stack kept.

### S5. Smell. LLD impact omits the two files the rulings change

Plan lines 436-439.

Evidence: `docs/lld/cache.md:182` "The folder viewer, an external consumer" records every budget the viewer process holds, and ruling 4 adds a `VolumeCache` budget there. `docs/lld/benchmarks.md:693-695` lists the viewer subjects, and ruling 5 adds two.

Fix: list `docs/lld/cache.md` and `docs/lld/benchmarks.md` under LLD impact.

### N1. Nitpick. The non-goal mapping misnames the moved stories

Plan lines 206-208 map "Linked cursor, slab modes, volume rendering and fusion slices" to F-252, F-253, F-255, F-256 and F-257. The allocation note (`allocation.json:2693`) and the backlog (`BACKLOG.md:440-445`) give fusion to F-254 and prior-study reading to F-257.

Fix: list F-252 cursor, F-253 slabs, F-254 fusion, F-255 and F-256 volume rendering, F-257 prior study.

### N2. Nitpick. One sprint citation points at the wrong lines

Plan lines 279-280 cite `CURRENT_SPRINT.md:63-65` for "a refusal keeps the last good frame". That rule is quoted at line 61. Lines 63-65 are "What done means", which is correct for the idle-host citation at line 371. The defect-class quote at lines 111-123 cites 59-61 and its ellipsis joins F-203's sentence to the F-252 and F-254 sentence, which reads as if all three cases were stated of F-203.

Fix: cite line 61 for the refusal rule and mark the join as two quoted sentences.

### N3. Nitpick. Citation drift

The route table runs `serve.rs:593-668`, not 653 (the DICOMweb routes are 656-664). `insert_posted` is defined at `held.rs:1582` and `serve.rs:2587` is its call. `present_plane` is `ortho.rs:49-65`. `lateral_length` is cited as both 510-512 and 511-513. AC2 cites `sample_world` (`ortho.rs:102-112`) but `reslice_oblique` runs its own inverse in `fill_oblique` (`ortho.rs:189-191`). Line 384 says "the library providers pre-size their buffers" while `reslice` starts from `Vec::new()` (`ortho.rs:136`).

Fix: correct each citation.

### N4. Nitpick. Open question 1's reason is true but leaves out one option

Plan lines 211-221 and 452-458. Verified: `crates/ocelli-wasm/src` holds `canvas.rs`, `cpu_resize.rs`, `lib.rs`, `panic.rs`, `remote.rs`, `remote_waveform.rs`, `session.rs`, `tier_label.rs`, `video.rs` and a `video/` directory, and `grep -rni "reslice\|volume\|ocelli_volume" crates/ocelli-wasm` finds nothing, so the wasm boundary has no volume or reslice surface. The reason holds under F-202's design that remote frames are decoded and drawn in the browser workers. The native process already receives remote instance bodies at `/dicweb/instance` (`serve.rs:781-792`), so a native-assisted remote MPR is a third option the operator could be offered, even if it is rejected for breaking F-202's posture.

Fix: name that option and the reason for excluding it in the consolidated operator question.

## Counts

Defects 9, Smells 5, Nitpicks 4.

## Verdict

Not ready. D1, D2 and D6 would each ship a plane drawn or valued wrongly with no test that turns red, D4 and D5 leave the route where the sprint's defect class actually enters without a geometry fixture, D7 leaves new geometry arithmetic undesigned, and D8 leaves the binding rulings out of the acceptance inventory. The plan stays draft on these as well as on the held operator question 1.
