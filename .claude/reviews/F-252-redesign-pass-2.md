F-252 redesign pass 2: 1 defects, 0 smells, 1 nitpicks.

Reviewed: `.claude/plans/F-252-design.md` at `d2fa09e5` (`git diff HEAD^ HEAD`), on branch `work/f-252-glm-s49` in `ocelli-wt/f252`, read only.

Verdict: one defect blocks approval. The plan claims the new `nearest_index` is "the rounding rule's one home", but the crate already has a private rounding function of the same name and nearly the same body. Everything else from pass 1 is closed, and the four lead rulings are applied.

## Pass 1 findings

| Finding | State | Evidence in the revised plan |
|---|---|---|
| D1 dead zone rows | Closed | AC8 adds x 0.625 and x 1.375, inside the dead zone and signed both ways, plus x 1.5 at exactly +0.5. Slice A's mutation list adds "dead zone deleted" and "`DEAD_ZONE_MM` 0.25" |
| D2 offset signs | Closed | AC8 offsets are signed `x - 1` against `(1,0,0)` (`sync.rs:61-63`). AC9 says "signed distance -0.25, absolute 0.25" |
| D3 old-plane threshold | Closed | AC9 adds the row held at `k = 0` with the point at z 6 |
| D4 OQ2 in documents | Closed | Documented in AC20, "User-facing documentation impact" and the glyph difference. Open questions reads "None open" |
| D5 gate arms | Closed | Each slice now lists arms. Slice D names the wasm32 volume clippy, `--with-size`, the unittest, `lint`, `types`, `packages`, `bindgen`, `device`, and `gpu` as recorded-unavailable |
| D6 cap boundary | Closed | AC6 has the exact cap and cap + 1, with `>=` rejected |
| S1 MPR commit | Closed by the lead's accepted choice | `volumeSendPlane` records the stamp in its closure, and `vp.mprShownStamp` is stored on an accepted facts reply. The cursor message is posted after the cells' loop and before `status` |
| S2 edges | Closed by ruling | Symmetric, ties at either face inward, beyond either face is `edge` |
| S3 half pixel | Closed | `PAGE_PIXEL_CENTRE` and its functions move to `ocelli-volume`. `value.rs:49`, `:68` and `:76-77` are the only current uses, and `ImagePoint` calls them through the `ocelli_viewport::link` re-export |
| S4 export count | Closed by the lead's accepted choice | The reason is stated in item 1 |
| S5 Start | Closed | "Dependencies, write ownership and resources" applies the Start ruling |
| S6 page write set | Closed | E1 names `onPointerMove` (shared with F-283, `page.html:9968-9971` verified), the toolbar, template, CSS and `paintOverlays`. E2 names `volumeFlush`, `volumeSendPlane`, `volumePlaneReply`, `volumeSetMode`, `volumeTrap` and `blankViewport` |
| S7 estimate | Closed | Effort and critical path are stated separately |
| S8 values and source spacing | Closed | AC3 row 3, AC5's T4 and S0, and `point_on_plane` carry the source zero-spacing refusal |
| N1 to N8 | Closed | One wording slip is new, N1 below |

## Recomputed values, all correct

- **AC8**, sagittal `i = 2`, `f = 2 + 2(x - 1)`, extent 4, admitted range -0.5 to 3.5.
  - Dead zone: x 0.625 has offset -0.375 and is `Kept`. Without the dead zone, `f = 1.25` names 1. x 1.375 has offset 0.375 and is `Kept`. Without it, `f = 2.75` names 3.
  - Exact dead-zone boundary: x 0.5 gives `f = 1`, `Moved(1)`. x 1.5 gives `f = 3`, `Moved(3)`.
  - Ties: x 0.25 gives `f = 0.5`, an interior tie, `Moved(1)`. x -0.25 gives `f = -0.5`, the lower face, inward to `Moved(0)`. x 1.75 gives `f = 3.5`, the upper face, inward to `Moved(3)`.
  - Beyond the faces: x -0.375 (`f = -0.75`) and x 1.875 (`f = 3.75`) both refuse `edge`.
  - Inside and axial: x 1.625 gives `f = 3.25`, `Moved(3)`. Axial z 4.75 gives `f = 2.375`, `Kept`.
  - `nearest_index` direct rows: 3.5 gives 3, -0.75 and 3.75 give `Edge`.
  - Each listed mutation turns at least one row red.
- **AC9.**
  - Held at `k = 2`, point at z 9: `f = 4.5 = extent - 0.5`, inward to `Moved(4)`. Signed distance against z 8 is 1, drawn at page `(1.5, 3.5)`.
  - Held at `k = 0`, point at z -5: `f = -2.5`, `edge`. Distance is exactly 5, `threshold`, which catches `<=`.
  - Held at `k = 4`, point at z 12.75: `f = 6.375`, `edge`, drawn at 4.75.
  - Held at `k = 0`, point at z 6: `Moved(3)`, distance 0, drawn at `(1.5, 3.5)`. Against the held plane it would be `threshold`.
- **AC3 row 3**: z 0, `None`, 20 with the point at z 10. Indexes 0 and 2 tie at 10 mm, so ties-up names 2. A `None` read as distance 0 names 1, and a tie to the lower index names 0.
- **AC5.**
  - T4 has Rows 1 and PixelSpacing `0\2`. `ImagePlane::new` admits a zero row spacing only with one row (`image_plane.rs` assembly, `spacing.row_mm <= 0.0 && dimensions.rows != 1`). Without the check, the substituted 1.0 gives `j = 4`, page y 4.5, `outside`. With it, the answer is `degenerate`.
  - S0, page `(2.5, 0.75)`: index `(2, 0.25)`. Without the check, world y is 0.25.
- **Signed zero**: Rust `{}` writes `-0`, `JSON.parse` gives `-0`, and `String(-0)` is `"0"`. So the value comes back as `0.0`, as stated.
- **no_std helpers.** The crate is `#![cfg_attr(not(test), no_std)]` (`lib.rs:11`). `floor_nonneg` is private at `ortho.rs:745-758`, with "`f64::floor` is not in `no_std`" at `:745`. `u32_from_nonneg_floor` exists at `ortho.rs:766-787`. Slice A owns both visibility changes.
- **Critical path**: 2.5 + 2.5 + 3 + 4.5 + 4.5 + 2 = 19 days. D's 4 days end at day 6.5, before E1 starts at day 8, so D is off the path. Effort is 21 to 25 days with a midpoint of 23.

New citations verified: `page.html:1337` (`SENTENCE`), `:2061` and `:2150-2156` (`blankViewport`), `:8444` (`paintOverlays`), `:9873`, `:9968-9971`, `:994-1020`, `F-283-design.md:688-694`, `bin/ocelli.sh:190-191`, `:337-364`, `:693-703` and `:800-802`, `test_pin_and_size_check.py:1444-1475`, `serve.rs:3839`, `subjects.json:281`, `link.rs:16` and `:47-50`, and `value.rs:49`.

## Defects

### D1. `nearest_index` is not the rounding rule's one home: `ortho.rs` already has one

Plan lines 375 and 409-427 (Scope item 1, "the rounding rule's one home ... no second copy exists"), slice A at line 942.

Evidence: `crates/ocelli-volume/src/ortho.rs:725-743` already defines a private `fn nearest_index(index: f64) -> Option<f64>`, "Nearest integer for a voxel index. Positive halves move away from zero". It is used by the reslice sampler at `ortho.rs:213-219`. Its body is the plan's proposed construction: `floor_nonneg`, then plus one when `index - base >= 0.5`, with a negative branch. It differs only at the faces. It answers `None` at exactly -0.5, has no upper bound and no extent, and returns `f64`. The plan adds a second function with the same name, in the same crate, built from the same `floor_nonneg` steps. That contradicts the lead's ruling that the rounding rule lives once, and the plan's own "no second copy exists". A future fix to one would not reach the other.

Amendment, in Scope item 1's `nearest_index` paragraph:

> The crate already rounds a voxel index in `ortho.rs:725-743` (`nearest_index`, private, used by the reslice sampler at `ortho.rs:213-219`). The interior rule, `floor_nonneg` plus one when the fraction is at least 0.5, moves into `sync.rs` as one private helper. Both the cursor's `nearest_index(f, extent)` and the sampler's voxel rounding call it, the sampler keeping its own refusal at -0.5 and below and the cursor adding the inward faces and the extent. The sampler's function is renamed `voxel_nearest` so the crate has one `nearest_index`. AC8's direct rows and the existing reslice tests are the regression.

Add `ortho.rs:725-743` and `:213-219` to slice A's write list, and add `cargo test -p ocelli-volume`'s reslice rows to its focused checks. Those rows are already in `bin/ocelli.sh test ocelli-volume`, so name them as the regression for the shared helper.

## Nitpicks

- N1. Lines 425 and 946: "`u32_from_nonneg_floor` (`ortho.rs:766-786`, made `pub(crate)`)". It is already `pub(crate)` at `ortho.rs:766`. Only `floor_nonneg` changes visibility.
