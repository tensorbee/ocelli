# F-256 review, pass 1

**Reviewed**: `34739026eaee3bceaa7c67db25db0e25d1a9fee8`
**Author / reviewer**: Codex implementation and independent reviewer qual_review
**Result**: 1 defect, 0 smells, 0 nitpicks

The reviewer checked the exact feature and corpus receipts and the
completed Tier B quiet acquisition. The tier measured 100 warmed
appearance edits, one submit for each accepted edit and an unchanged
brick upload count of two in each session. Its median was 7.2 ms.

## Defect

AC4, same-worker source replacement. Set appearance and clipping on a
3D local series, enter Acquired MPR, select another series in the same
folder and return to 3D. The page replaces the generation, series and
residency but retains the previous appearance and flight. The worker
initializes the new residency's default appearance. The first new ray
can show its default pixels under the previous source's controls. Add
Clip can also use the earlier source's patient-space centre or planes.
The existing whole-folder test retires the worker, which leaves this
same-worker path uncovered. The repair needs to bind appearance to the
current source generation, preserve settings within the same residency,
and discard a pending old appearance reply during the change.

See `examples/folder-viewer/src/page.html:6585-6643,7271-7310,19035-19050,19605-19666`
and `crates/ocelli-wasm/src/volume.rs:2813-2818`.

The review was read-only. The current source remains open for the
ownership repair and its actual same-folder browser control.
