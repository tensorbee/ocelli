# F-203 design review, pass 8

- Plan: `.claude/plans/F-203-design.md`, 1846 lines
- sha256: `31bcf697fa849d4dee8f98e1fdfb93aa391fe55daea1c2bce8c23fa257c64311`
- Branch: `sprint/s49`, HEAD `310dc091`, plan modified in the working tree
- Reviewer: independent design reviewer, read only
- Prior pass: `rev-d203g/F-203-design-pass-7.md` (0 defects, 2 smells, 1 nitpick), plan sha256 `6c160054...`
- Scope: the pass 7 fixes (the "### Pass 7 write-set additions" subsection at 1424-1427, Tests rows 1441 and 1442, the closing LLD impact paragraph at 1500-1507), checked against the tree and against the rest of the plan

## Counts

Defect 0, Smell 3, Nitpick 1. Verdict: not ready for implementation. All three smells are text fixes to the write set, the regression row and the LLD and user-documentation impact, with no design change.

## Pass 7 disposition

| Finding | Disposition | Evidence |
|---------|-------------|----------|
| P7-S1 | Closed for `show_ortho` and `present_plane`, open for the tier C twin (P8-S1) and the `more.html` snippet (P8-S2) | 1426 adds `tests/ortho.rs` and `tests/oblique.rs` with `Background::Refuse` at every existing call and no assertion changed, and row 1442 states it, including that `oblique.rs:57-61`'s absent-sample refusal holds under `Refuse`. Verified call sites: `ortho.rs` `present_plane` at 31, 38, 54, 71 and `show_ortho` at 316, 334, 383, 399, 443, 482, 492, `oblique.rs` `present_plane` at 25, 39, 47, 57. The only non-test callers are `graph.rs:4151` (inside `show_ortho`, already in the write set) and `more.html:384` |
| P7-S2 | Closed for the four named sentences, one further sentence open (P8-S3) | 1500-1507 names `volumes.md` 226-228 and `viewport.md` 281-283, 285, 291-292 and states the replacement content. Verified: `volumes.md:226-227` "adds no shader and no second upload", `viewport.md:281-282` the unconditional `PlaneIncomplete`, `:285` "adds no pass variant", `:290-291` "does not add a second GPU upload" (the plan's "around 291 to 292" is one line late, harmless) |
| P7-N1 | Closed | Row 1441's wrong-implementation cell now carries AC12's oversize case: an `OrthoImage` one texel wider than `max_texture_dimension_2d` returns `OrthoError::Upload(UploadError::ExtentUnavailable)`, previous texture and upload count unchanged |

## New findings

### P8-S1. Smell. `present_cpu_plane` gains a background mode but its existing tests live in `tests/cpu_plane.rs`, which is outside the write set, and row 1442 cites the wrong files for its refusal

Plan write set 1281-1283 ("the post-`raster_into` background on `present_cpu_plane`"), row 1441 ("the default mode without the background still refuses `OrthoError::PlaneIncomplete`"), the tier C oblique draw at 1009, and regression row 1442, which names "`present_cpu_plane` on a linear raster" and places it in `tests/ortho.rs` and `tests/oblique.rs`.

Evidence. Neither `tests/ortho.rs` nor `tests/oblique.rs` calls `present_cpu_plane` (grep finds none). Its tests are `crates/ocelli-render/tests/cpu_plane.rs`, calls at 79, 106, 129, 172. The linear raster refusal is `cpu_plane.rs:122-139`, and `cpu_plane.rs:58-88` builds an oblique plane with an absent sample (`mix_plane(2)`) and asserts `PlaneIncomplete` with the output buffer untouched. That is the tier C copy of the case P7-S1 named for `oblique.rs:57`: the oblique case whose mode F-203 changes. A tier C oblique must draw under the mask, so `present_cpu_plane` gains a mode, the four calls stop compiling, and an implementer editing them freely could pass mask mode at 79 and drop the only assertion that an absent oblique sample is refused on tier C in refuse mode.

Fix. Add `crates/ocelli-render/tests/cpu_plane.rs` to the Pass 7 write-set additions as the same mechanical update, `Background::Refuse` at every existing `present_cpu_plane` call and every assertion unchanged, and correct row 1442's Where cell to name `tests/cpu_plane.rs` for the `present_cpu_plane` refusals.

### P8-S2. Smell. The `more.html` addition names a `show_ortho` call the snippet does not contain, and the snippet's tier sentence becomes false

Plan 1427: "the snippet showing the `show_ortho` call gains the parameter".

Evidence. `examples/folder-viewer/src/more.html:382-385` holds no `show_ortho` call. It shows `present_plane(tier, &axial, |samples| upload(samples))?` at 384 and `present_cpu_plane(&mut raster, &view, &presentation, &axial, quality, &mut out)?` at 385, and `show_ortho` appears only in the prose at 387. Both shown functions gain the background mode under the write set (1281-1283). The same line 387 says "An absent sample or a raster refusal writes nothing", which is false under `Background::Mask` on every tier. The User-facing documentation impact section (1509-1519) names neither change, so an implementer following it updates the MPR section at 354-356 and leaves a library snippet that no longer compiles against the published API.

Fix. Reword 1427 to: the `present_plane` and `present_cpu_plane` lines at 384-385 gain the background argument, and the sentence at 387 states that an absent sample refuses under `Background::Refuse` and draws byte 0 under `Background::Mask`. Name the same lines in the User-facing documentation impact paragraph.

### P8-S3. Smell. The LLD impact misses the tier C sentence in `docs/lld/volumes.md` that F-203 makes false

Plan LLD impact 1500-1507.

Evidence. `docs/lld/volumes.md:232-233`: "An absent sample or a raster refusal writes nothing." The plan applies the background after `raster_into` on tier C (735, 1009, 1794), so under `Background::Mask` an absent sample draws byte 0 on tier C. The paragraph names only the tier A and B sentences of `volumes.md`. The as-built LLD would keep describing the pre-F-203 tier C refusal as unconditional.

Fix. Add `docs/lld/volumes.md` around 232-233 to the closing paragraph, with the same rule: `PlaneIncomplete` under `Background::Refuse`, byte 0 at absent samples after `raster_into` under `Background::Mask`.

### P8-N1. Nitpick. The write set's `volumes.md` entry says four new functions while the LLD impact names five, and the pass 7 additions sit outside the write-set section

Plan 1296 "`docs/lld/volumes.md` (the four new functions beside the reslice section)" against 1494-1496, which lists five (`frame_plane`, `group_planes`, `Volume::assemble_planes`, `named_plane`, `oblique_plane`). Separately, "### Pass 7 write-set additions" at 1424 is a subsection of "## Boundary and tier", not of "## Dependencies, write ownership and resources" (1217), so a reader of the write set does not meet it there. Fix: say five at 1296, and either move the subsection under 1217 or add one line at the end of the write set pointing to it.

## Checked and consistent

- Nothing elsewhere in the plan contradicts the `Background::Refuse` mechanical update: the named-plane guard at 735-737 and AC7 1097 both keep `Refuse` for named planes and `Mask` for obliques.
- The LLD impact paragraph's replacement content agrees with the body (710-738) and the pass 5 ruling at 1788-1795: mask after the LUT, same upload, all-present mask on a non-orthographic upload.
- Not raised: `present_plane`'s upload closure is `FnOnce(&[f32])` today (`ortho.rs:49-53`), and mask mode must hand the mask to the upload as well, so the existing closures may change shape as well as gain the argument. The plan leaves that shape to the implementer and "no assertion changed" still holds.

## Commands run

- `shasum -a 256` and `grep -n '^#'` over the plan, `sed -n` over 700-745, 1272-1300, 1415-1520, 1788-1800, 1837-1846
- `grep -n "show_ortho\|present_plane"` over `crates/ocelli-render/tests/ortho.rs` and `oblique.rs`, `grep -rn "present_plane(\|show_ortho(\|present_cpu_plane"` over `crates` and `examples/folder-viewer/src`
- `sed -n` over `crates/ocelli-render/src/ortho.rs:40-140`, `graph.rs:4138-4160`, `crates/ocelli-render/tests/cpu_plane.rs:56-90`, `examples/folder-viewer/src/more.html:375-392`, `docs/lld/volumes.md:220-240`, `docs/lld/viewport.md:275-300`
